using System;
using System.Text;
using Newtonsoft.Json;

// Kosmik Control action, version 4. Streamer.bot > Execute C# Code. No triggers.
// Never bind this action to chat: it can change titles, send messages, moderate and start raids.
public class CPHInline
{
    public class Request
    {
        public string id, operation, platform, broadcast, account, beforeTitle, beforeCategory, title, category;
        public string text, message, user, login;
        public long expires, since;
        public int seconds;
        public bool clip;
    }

    public class Response
    {
        public string account, name, title, category, error, clip, picture, art, video;
        public System.Collections.Generic.Dictionary<string, string> pictures;
        public bool? titleAccepted, categoryAccepted, accepted, marker, streaming;
        public int version;
    }

    // Streamer.bot can hand the same arguments to two runs that start together. Each request runs once.
    // Not a HashSet: that one needs a reference a new C# sub-action doesn't have.
    private static readonly System.Collections.Generic.Dictionary<string, bool> Seen = new System.Collections.Generic.Dictionary<string, bool>();

    private static bool Same(string a, string b)
    {
        return String.Equals(a, b, StringComparison.OrdinalIgnoreCase);
    }

    private Response Inspect(Request r)
    {
        var result = new Response();
        if (r.platform == "Twitch")
        {
            var account = CPH.TwitchGetBroadcaster();
            if (account == null) throw new Exception();
            var channel = CPH.TwitchGetExtendedUserInfoById(account.UserId);
            if (channel == null) throw new Exception();
            result.account = account.UserId;
            result.name = account.UserName;
            result.title = channel.ChannelTitle;
            result.category = channel.Game;
            result.picture = channel.ProfileImageUrl;
            result.art = channel.GameId;
        }
        else if (r.platform == "Kick")
        {
            var account = CPH.KickGetBroadcaster();
            if (account == null) throw new Exception();
            result.account = account.UserId;
            result.name = account.UserName;
            // 1.0.7 does not expose current Kick metadata on its broadcaster object.
        }
        else if (r.platform == "YouTube" && !String.IsNullOrWhiteSpace(r.broadcast))
        {
            var account = CPH.YouTubeGetBroadcaster();
            if (account == null) throw new Exception();
            foreach (var live in CPH.YouTubeGetMonitoredBroadcasts())
            {
                if (live.Id != r.broadcast || live.ChannelId != account.UserId ||
                    live.Status == "complete" || live.Status == "revoked") continue;
                result.account = live.ChannelId;
                result.name = account.UserName;
                result.title = live.Title;
                result.category = live.CategoryName;
                break;
            }
        }
        if (String.IsNullOrWhiteSpace(result.account)) throw new Exception();
        return result;
    }

    private bool SetTitle(Request r)
    {
        if (r.platform == "Twitch") return CPH.SetChannelTitle(r.title);
        if (r.platform == "Kick") return CPH.KickSetTitle(r.title);
        return CPH.YouTubeSetTitle(r.title, r.broadcast);
    }

    private bool SetCategory(Request r)
    {
        if (r.platform == "YouTube") return CPH.YouTubeSetCategory(r.category, r.broadcast);
        if (r.platform == "Kick")
        {
            var category = CPH.KickSetCategory(r.category);
            return category != null && Same(category.Name, r.category);
        }
        var game = CPH.SetChannelGame(r.category);
        return game != null && Same(game.Name, r.category);
    }

    private Response Apply(Request r)
    {
        var result = Inspect(r);
        if (r.account != result.account || r.beforeTitle != result.title || r.beforeCategory != result.category)
        {
            result.error = "stale";
            return result;
        }
        // One field failing must not hide that the other one changed.
        if (!String.IsNullOrWhiteSpace(r.title) && r.title != result.title)
        {
            try { result.titleAccepted = SetTitle(r); } catch { result.titleAccepted = false; }
        }
        if (!String.IsNullOrWhiteSpace(r.category) && !Same(r.category, result.category))
        {
            try { result.categoryAccepted = SetCategory(r); } catch { result.categoryAccepted = false; }
        }
        return result;
    }

    // The send methods return nothing: seeing the message in chat is the only proof it arrived.
    private void Send(Request r)
    {
        bool reply = !String.IsNullOrWhiteSpace(r.message);
        if (r.platform == "Twitch")
        {
            if (reply) CPH.TwitchReplyToMessage(r.text, r.message, false); else CPH.SendMessage(r.text, false);
        }
        else if (r.platform == "Kick")
        {
            if (reply) CPH.KickReplyToMessage(r.text, r.message, false); else CPH.SendKickMessage(r.text, false);
        }
        else if (r.platform == "YouTube")
        {
            if (String.IsNullOrWhiteSpace(r.broadcast)) CPH.SendYouTubeMessageToLatestMonitored(r.text, false);
            else CPH.SendYouTubeMessage(r.text, false, true, r.broadcast);
        }
        else throw new Exception();
    }

    private bool? Moderate(Request r)
    {
        bool twitch = r.platform == "Twitch", kick = r.platform == "Kick", youtube = r.platform == "YouTube";
        if (r.operation == "delete")
        {
            if (twitch) return CPH.TwitchDeleteChatMessage(r.message, false);
            if (kick) return CPH.KickDeleteChatMessage(r.message);
        }
        else if (r.operation == "timeout")
        {
            if (twitch) return CPH.TwitchTimeoutUser(r.login, r.seconds);
            if (kick) return CPH.KickTimeoutUser(r.login, r.seconds);
            if (youtube) return CPH.YouTubeTimeoutUserById(r.user, r.seconds, r.broadcast);
        }
        else if (r.operation == "ban")
        {
            if (twitch) return CPH.TwitchBanUser(r.login);
            if (kick) return CPH.KickBanUser(r.login);
            if (youtube) return CPH.YouTubeBanUserById(r.user, r.broadcast);
        }
        return null;
    }

    // Marker and clip results use types Streamer.bot's own compiler can't see without extra references,
    // so these two are called by name.
    private static object Call(object host, string name, params object[] args)
    {
        var types = new System.Collections.Generic.List<Type>(host.GetType().GetInterfaces());
        types.Insert(0, host.GetType());
        foreach (var type in types)
            foreach (var method in type.GetMethods())
                if (method.Name == name && method.GetParameters().Length == args.Length) return method.Invoke(host, args);
        throw new MissingMethodException(name);
    }

    private static string Text(object from, string name)
    {
        return from == null ? null : from.GetType().GetProperty(name).GetValue(from, null) as string;
    }

    // One of the clips made since a moment, by chance. Without any, everything stays empty.
    private Response Clip(Request r)
    {
        var result = new Response();
        var account = CPH.TwitchGetBroadcaster();
        if (account == null) throw new Exception();
        var start = DateTimeOffset.FromUnixTimeMilliseconds(r.since).UtcDateTime;
        var all = Call(CPH, "GetClipsForUserById", account.UserId, start, DateTime.UtcNow, 100, null) as System.Collections.IList;
        if (all == null || all.Count == 0) return result;
        var one = all[new Random().Next(all.Count)];
        result.clip = Text(one, "Url");
        result.title = Text(one, "Title");
        result.name = Text(one, "CreatorName");
        result.picture = Text(one, "ThumbnailUrl");
        // Needs a permission the account may not have: without it there is still a picture and a link.
        try { result.video = Text(Call(CPH, "TwitchGetClipDownloadUrls", Text(one, "Id")), "LandscapeDownloadUrl"); } catch { }
        return result;
    }

    private Response Run(Request r)
    {
        var result = new Response();
        switch (r.operation)
        {
            case "hello":
                try { result.streaming = CPH.ObsIsStreaming(0); } catch { }
                return result;
            case "read":
                return Inspect(r);
            case "clip":
                return Clip(r);
            case "people":
                // Twitch chat comes without profile pictures. An empty one means there is nothing to ask again.
                result.pictures = new System.Collections.Generic.Dictionary<string, string>();
                foreach (var one in (r.user ?? "").Split(','))
                {
                    string picture = null;
                    try
                    {
                        var person = CPH.TwitchGetExtendedUserInfoById(one);
                        if (person != null) picture = person.ProfileImageUrl;
                    }
                    catch { }
                    result.pictures[one] = picture ?? "";
                }
                return result;
        }
        long now = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        if (r.expires < now || r.expires > now + 60000)
        {
            result.error = "expired";
            return result;
        }
        switch (r.operation)
        {
            case "apply":
                return Apply(r);
            case "send":
                Send(r);
                result.accepted = true;
                break;
            case "delete":
            case "timeout":
            case "ban":
                result.accepted = Moderate(r);
                if (result.accepted == null) result.error = "unsupported";
                break;
            case "moment":
                try { result.marker = Call(CPH, "CreateStreamMarker", r.text ?? "") != null; } catch { result.marker = false; }
                if (r.clip)
                {
                    try
                    {
                        var made = Call(CPH, "CreateClip", null, 30);
                        if (made != null) result.clip = made.GetType().GetProperty("Url").GetValue(made, null) as string;
                    }
                    catch { }
                }
                break;
            case "ad":
                result.accepted = CPH.TwitchRunCommercial(r.seconds);
                break;
            case "raid":
                result.accepted = CPH.TwitchStartRaidByName(r.login);
                break;
            case "unraid":
                result.accepted = CPH.TwitchCancelRaid();
                break;
            case "shoutout":
                result.accepted = CPH.TwitchSendShoutoutByLogin(r.login);
                break;
            default:
                result.error = "unsupported";
                break;
        }
        if (result.accepted == false) result.error = "refused";
        return result;
    }

    public bool Execute()
    {
        string encoded;
        if (!CPH.TryGetArg<string>("kosmikControlV1", out encoded)) return false;
        Request r;
        try
        {
            r = JsonConvert.DeserializeObject<Request>(Encoding.UTF8.GetString(Convert.FromBase64String(encoded)));
        }
        catch { return false; }
        Guid id;
        if (r == null || !Guid.TryParse(r.id, out id)) return false;
        lock (Seen)
        {
            if (Seen.Count > 500) Seen.Clear();
            if (Seen.ContainsKey(r.id)) return true;
            Seen[r.id] = true;
        }
        Response result;
        try { result = Run(r); }
        catch { result = new Response { error = "failed" }; }
        result.version = 4;
        CPH.WebsocketBroadcastJson(JsonConvert.SerializeObject(new { kosmikControlV1 = r.id, result }));
        return true;
    }
}
