// Compile with Control.cs and Newtonsoft.Json in an isolated temp directory.
// Fake all platform calls. No running Streamer.bot instance is involved.
using System;
using System.Text;
using Newtonsoft.Json;

public class FakeClip
{
    public string Id { get { return "c1"; } }
    public string Url { get { return "https://clips.example/c1"; } }
    public string Title { get { return "Wow"; } }
    public string CreatorName { get { return "fan"; } }
    public string ThumbnailUrl { get { return "https://t.example/1.jpg"; } }
}
public class FakeDownload { public string LandscapeDownloadUrl { get; set; } }

public class FakeHost
{
    public static string Payload, Reply, LastChange;
    public static bool TryGetArg<T>(string name, out T value)
    {
        value = (T)(object)Payload;
        return name == "kosmikControlV1";
    }
    public static void WebsocketBroadcastJson(string json) { Reply = json; }
    public string ProfileImageUrl = "https://p.example/a.png", GameId = "77", UserId = "owner", UserName = "Channel", ChannelTitle = "Old", Game = "Game";
    public string Id, ChannelId = "owner", Status = "ready", Title = "Old", CategoryName = "Game", Name;
    public static FakeHost TwitchGetBroadcaster() { return new FakeHost(); }
    public static FakeHost TwitchGetExtendedUserInfoById(string id) { return new FakeHost(); }
    public static FakeHost KickGetBroadcaster() { return new FakeHost(); }
    public static FakeHost YouTubeGetBroadcaster() { return new FakeHost(); }
    public static FakeHost[] YouTubeGetMonitoredBroadcasts()
    {
        return new [] { new FakeHost {Id="first"}, new FakeHost {Id="second"},
            new FakeHost {Id="closed", Status="complete"}, new FakeHost {Id="other", ChannelId="other"} };
    }
    public static bool SetChannelTitle(string title) { LastChange += "T"+title; return true; }
    public static FakeHost SetChannelGame(string game) { LastChange += "T"+game; return new FakeHost{Name=game}; }
    public static bool KickSetTitle(string title) { LastChange += "K"+title; return true; }
    public static FakeHost KickSetCategory(string game) { LastChange += "K"+game; return new FakeHost{Name=game}; }
    public static bool YouTubeSetTitle(string title,string id) { LastChange += id+title; return true; }
    public static bool YouTubeSetCategory(string game,string id) { LastChange += id+game; return true; }

    public string Url { get { return "https://clips.example/1"; } }
    public static bool Refuse, NoClips;
    public static System.DateTime From;
    public static System.Collections.Generic.List<FakeClip> GetClipsForUserById(string user, DateTime start, DateTime end, int count, bool? featured)
    {
        From = start;
        var all = new System.Collections.Generic.List<FakeClip>();
        if (!NoClips) all.Add(new FakeClip());
        return all;
    }
    public static FakeDownload TwitchGetClipDownloadUrls(string id) { if (Refuse) throw new Exception(); return new FakeDownload { LandscapeDownloadUrl = "https://v.example/"+id+".mp4" }; }
    public static bool ObsIsStreaming(int connection) { return true; }
    public static void SendMessage(string text, bool bot) { LastChange += "T:"+text; }
    public static void TwitchReplyToMessage(string text, string id, bool bot) { LastChange += "T>"+id+text; }
    public static void SendKickMessage(string text, bool bot) { LastChange += "K:"+text; }
    public static void KickReplyToMessage(string text, string id, bool bot) { LastChange += "K>"+id+text; }
    public static void SendYouTubeMessage(string text, bool bot, bool fallback, string id) { LastChange += "Y"+id+text; }
    public static void SendYouTubeMessageToLatestMonitored(string text, bool bot) { LastChange += "Y*"+text; }
    public static bool TwitchDeleteChatMessage(string id, bool bot) { LastChange += "Tdel"+id; return !Refuse; }
    public static bool KickDeleteChatMessage(string id) { LastChange += "Kdel"+id; return true; }
    public static bool TwitchTimeoutUser(string user, int seconds) { LastChange += "Tout"+user+seconds; return true; }
    public static bool KickTimeoutUser(string user, int seconds) { LastChange += "Kout"+user+seconds; return true; }
    public static bool YouTubeTimeoutUserById(string user, int seconds, string id) { LastChange += "Yout"+user+seconds+id; return true; }
    public static bool TwitchBanUser(string user) { LastChange += "Tban"+user; return true; }
    public static bool KickBanUser(string user) { LastChange += "Kban"+user; return true; }
    public static bool YouTubeBanUserById(string user, string id) { LastChange += "Yban"+user+id; return true; }
    public static FakeHost CreateStreamMarker(string text) { LastChange += "mark"+text; return new FakeHost(); }
    public static FakeHost CreateClip(string title, int seconds) { LastChange += "clip"; return new FakeHost(); }
    public static bool TwitchRunCommercial(int seconds) { LastChange += "ad"+seconds; return true; }
    public static bool TwitchStartRaidByName(string user) { LastChange += "raid"+user; return true; }
    public static bool TwitchCancelRaid() { LastChange += "unraid"; return true; }
    public static bool TwitchSendShoutoutByLogin(string user) { LastChange += "so"+user; return true; }

    static void Reports(string part)
    {
        if (!Reply.Contains(part)) throw new Exception("Expected "+part+" in "+Reply);
    }
    static void Check(CPHInline.Request r, string expected)
    {
        r.id = Guid.NewGuid().ToString();
        LastChange = Reply = "";
        Payload = Convert.ToBase64String(Encoding.UTF8.GetBytes(JsonConvert.SerializeObject(r)));
        if (!new CPHInline().Execute() || !Reply.Contains(r.id) || LastChange != expected)
            throw new Exception("Unexpected action result: "+LastChange);
    }
    public static void Main()
    {
        var r = new CPHInline.Request {id=Guid.NewGuid().ToString(), operation="read",
            platform="YouTube", account="owner", beforeTitle="Old", beforeCategory="Game", title="New",
            expires=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+15000, broadcast="second"};
        Check(r,"");
        r.operation="apply";
        Check(r,"secondNew");
        foreach (string invalid in new [] {"closed","other","","missing"}) { r.broadcast=invalid; Check(r,""); }
        r.platform="Twitch";
        Check(r,"TNew");
        r.beforeTitle="Changed";
        Check(r,"");
        r.beforeTitle="Old";
        r.account="different";
        Check(r,"");
        r.account="owner";
        r.title=null;
        r.category="Music";
        Check(r,"TMusic");
        r.platform="Kick";
        r.beforeTitle=r.beforeCategory=null;
        Check(r,"KMusic");
        r.expires=1;
        Check(r,"");
        Reports("expired");

        var o = new CPHInline.Request {id=Guid.NewGuid().ToString(), operation="hello"};
        Check(o,"");
        Reports("\"version\":4");
        Reports("\"streaming\":true");
        o.operation="people"; o.user="5,6"; Check(o,""); Reports("\"pictures\":{\"5\":\"https://p.example/a.png\",\"6\"");
        o.operation="read"; o.platform="Twitch"; Check(o,""); Reports("\"art\":\"77\"");
        o.operation="clip"; o.since=1767225600000; Check(o,""); Reports("\"clip\":\"https://clips.example/c1\""); Reports("v.example/c1.mp4"); Reports("\"name\":\"fan\"");
        if (From != new DateTime(2026,1,1,0,0,0,DateTimeKind.Utc)) throw new Exception("Clips from another moment: "+From);
        Refuse=true; Check(o,""); Reports("t.example/1.jpg"); Reports("\"video\":null"); Refuse=false;
        NoClips=true; Check(o,""); Reports("\"clip\":null"); Reports("\"error\":null");
        o.text="hola"; o.login="troll"; o.user="u1"; o.seconds=600;
        o.operation="send"; o.platform="Twitch";
        Check(o,"");
        Reports("expired");
        o.expires=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+15000;
        Check(o,"T:hola");
        o.message="m1"; Check(o,"T>m1hola");
        o.platform="Kick"; Check(o,"K>m1hola");
        o.message=null; Check(o,"K:hola");
        o.platform="YouTube"; Check(o,"Y*hola");
        o.broadcast="b"; Check(o,"Ybhola");
        o.platform="Discord"; Check(o,""); Reports("failed");
        o.message="m1";
        foreach (string row in new [] {"delete Twitch Tdelm1","delete Kick Kdelm1","timeout Twitch Touttroll600","timeout Kick Kouttroll600",
            "timeout YouTube Youtu1600b","ban Twitch Tbantroll","ban Kick Kbantroll","ban YouTube Ybanu1b"})
        {
            var p = row.Split(' ');
            o.operation=p[0]; o.platform=p[1];
            Check(o,p[2]);
            Reports("\"accepted\":true");
        }
        o.operation="delete"; o.platform="YouTube"; Check(o,""); Reports("unsupported");
        Refuse=true; o.platform="Twitch"; Check(o,"Tdelm1"); Reports("refused");
        o.operation="moment"; Check(o,"markhola"); Reports("\"marker\":true");
        o.clip=true; Check(o,"markholaclip"); Reports("clips.example");
        o.operation="ad"; o.seconds=60; Check(o,"ad60");
        o.operation="raid"; Check(o,"raidtroll");
        o.operation="unraid"; Check(o,"unraid");
        o.operation="shoutout"; Check(o,"sotroll");
        LastChange = Reply = "";
        if (!new CPHInline().Execute() || LastChange != "" || Reply != "") throw new Exception("A repeated request ran again");
        o.operation="format-disk"; Check(o,""); Reports("unsupported");
        Console.WriteLine("PASS action read, targets, stale state, individual fields, chat, moderation, Twitch tools and expiry");
    }
}
