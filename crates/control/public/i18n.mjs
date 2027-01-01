const EN = {
  'tab.live':'Live', 'tab.info':'Stream info', 'tab.overlays':'Overlays', 'tab.setup':'Setup',
  'look':'Appearance', 'language':'Language', 'close':'Close', 'copy':'Copy', 'copied':'Copied', 'copy.failed':'Copy failed',
  'offline.control':'Kosmik Suite isn\'t running. This page comes back when it starts.',

  'chip.live':'live', 'chip.ready':'chat connected', 'chip.off':'not connected', 'chip.unknown':'unknown', 'chip.viewers':'{n} watching', 'chip.quiet':'last message {time} ago', 'chip.stale':'viewer count is old',

  'filter.reply':'To answer', 'filter.search':'Search', 'filter.settings':'Chat settings', 'filter.any':'All chats',
  'set.time':'Time', 'set.badges':'Badges', 'set.compact':'Compact', 'set.events':'Activity here too', 'set.size':'Text size',
  'set.highlight':'Highlight a word', 'set.ignore':'Ignore people', 'set.ignore.hint':'bot1, bot2', 'set.commands':'Hide !commands', 'set.clear':'Clear chat here',
  'chip.off.why':'Streamer.bot isn\'t connected to this chat', 'chip.hide':'click to hide', 'chip.show':'hidden, click to show',
  'chat.which':'Chats shown', 'chat.all':'All chats', 'chat.only':'Only {list}', 'chat.hidden':'Hidden: {list}', 'chat.reply':'Only messages waiting for an answer', 'chat.search':'Only with "{text}"', 'chat.everything':'Show everything',
  'pane.show':'Panels shown', 'pane.chat':'Chat', 'pane.activity':'Activity', 'pane.info':'Stream info', 'pane.tools':'Tools', 'pane.on':'Click to hide this panel', 'pane.off':'Click to show this panel', 'pane.hide':'Hide this panel', 'pane.reset':'Reset layout',
  'pane.move':'Drag to move this panel. The arrow keys move it too.', 'pane.size':'Drag to resize. Double-click for equal sizes.', 'pane.split':'Drag to resize',
  'empty.live':'No messages yet.', 'empty.filtered':'Nothing here matches what you chose to see.', 'empty.reply':'Nobody is waiting for an answer.', 'empty.events':'Follows, subs, raids and tips show up here.', 'empty.bot':'Chat appears here when Streamer.bot starts.',
  'jump':'Back to live', 'jump.n':'Back to live · {n} new',
  'first':'new', 'actions':'Actions', 'deleted':'deleted', 'banned':'timed out or banned', 'cleared':'chat cleared', 'hidden':'hidden on stream',

  'act.reply':'Reply', 'act.show':'Show on stream', 'act.done':'Done', 'act.undone':'Not done', 'act.hide':'Hide on stream', 'act.delete':'Delete', 'act.timeout':'Timeout 10 min', 'act.ban':'Ban', 'act.ban.sure':'Ban {name}?', 'act.shoutout':'Shout out', 'act.thanked':'Thanked',
  'done.delete':'Message deleted', 'done.timeout':'{name} is timed out for 10 minutes', 'done.ban':'{name} is banned', 'done.hide':'Hidden on stream', 'done.shoutout':'Shoutout sent to {name}',
  'failed.action':'That didn\'t happen: {why}', 'done.clear':'Cleared here only. The activity and the chat on stream stay as they were.',
  'info.delete.sure':'Delete “{name}”?', 'info.kept':'Nothing was changed: {why}', 'info.update.fix':'Fix the title first', 'st.issue':'Check the title', 'st.partial':'Category updated. The title wasn\'t sent.',
  'ov.range':'It goes from {min} to {max}', 'ov.resize.failed':'OBS didn\'t take the new size. Set {w} × {h} in the source, or change the size again.', 'obs.own':'In OBS its source is {w} × {h}, changed by hand.', 'obs.own.scale':'It is stretched to {x}% × {y}%.', 'obs.reset':'Back to the normal size in OBS', 'obs.reset.done':'Done. It kept its place.',
  'failed.moderate':'Hidden on stream, but {platform} didn\'t do it: {why}',

  'send.to':'Send to', 'send.placeholder':'Write to {where}', 'send.placeholder.none':'Choose a chat', 'send.reply':'Replying to {name}', 'send.button':'Send', 'send.cancel':'Cancel reply',
  'send.links':'Twitch doesn\'t want simulcasters sending its viewers to a stream elsewhere. Untick Twitch for this link?', 'send.long':'{platform} allows {n} characters',
  'sent':'Sent', 'sent.partial':'{platform}: {why}',

  'tool.moment':'Moment', 'tool.poll':'Poll', 'tool.clock':'Timer', 'tool.timer':'Countdown', 'tool.hide':'Hide chat', 'tool.show':'Show chat', 'tool.more':'More',
  'moment.saved':'Moment saved', 'moment.marker':'with a Twitch marker', 'moment.clip':'and a clip', 'moment.local':'only here: {why}', 'moment.list':'Moments', 'moment.none':'Press Moment when something good happens. It saves the time here, and a Twitch marker and clip when possible.', 'moment.copy':'Copy list', 'moment.clear':'Delete all', 'moment.clear.sure':'Delete all moments?', 'moment.clips':'Also make a Twitch clip', 'moment.open':'clip',
  'poll.question':'Question', 'poll.option':'Option {n}', 'poll.start':'Start poll', 'poll.end':'End now', 'poll.hide':'Hide', 'poll.hint':'People type the number in any of the three chats. One vote per account; the last one counts.', 'poll.open':'Poll open', 'poll.closing':'Last votes', 'poll.done':'Poll closed', 'poll.votes':'{n} votes', 'poll.seconds':'{n} s',
  'timer.screen':'Screen', 'timer.minutes':'{n} min', 'timer.add':'+1 min', 'timer.clear':'Stop', 'timer.hint':'Counts down on that overlay. Its text is under Overlays.', 
  'screen.starting':'Starting soon', 'screen.brb':'Be right back', 'screen.ending':'Ending',
  'twitch.ad':'Run ads on Twitch', 'twitch.raid':'Raid on Twitch', 'twitch.raid.name':'Channel name', 'twitch.raid.go':'Raid', 'twitch.raid.sure':'Raid {name}?', 'twitch.raid.cancel':'Cancel raid', 'twitch.ad.sure':'Run {n} s?', 'done.ad':'Ads are running', 'done.raid':'Raid to {name} started', 'done.unraid':'Raid cancelled', 'raid.others':'A raid only moves Twitch viewers. Kick and YouTube keep watching until you stop.',

  'ban.suggest':'You\'re in {name}. Update {where}?', 'ban.suggest.new':'You\'re in {name}. It has no preset yet.', 'ban.update':'Update', 'ban.later':'Not now', 'ban.setup':'Set it up', 'ban.updating':'Updating {name}…',
  'ban.raid':'{name} is raiding with {n}', 'ban.featured':'On stream: {name}', 'ban.pin':'Keep', 'ban.hide':'Hide', 'ban.ad':'Ads on Twitch: {time} left', 'ban.chat':'Chat is hidden on stream', 'ban.dropped':'{platform} chat disconnected. Streamer.bot is reconnecting.', 'ban.broadcast':'More than one YouTube stream is ready.', 'ban.choose':'Choose',
  'ban.offline':'Streamer.bot isn\'t open.', 'ban.auth':'Streamer.bot wants its password.', 'ban.denied':'Streamer.bot rejected the password.', 'ban.action':'Chat works. To send, moderate and update titles, finish the setup.', 'ban.old':'New buttons need the updated Streamer.bot code.', 'ban.open':'Open setup',
  'now':'On your channels', 'now.none':'Not known yet',

  'info.preset':'Preset', 'info.manual':'No preset', 'info.active':'{name} · playing now', 'info.new':'New', 'info.new.name':'New preset', 'info.name':'Preset name', 'info.delete':'Delete preset',
  'info.game':'Game or topic', 'info.title':'Title', 'info.title.hint':'Empty leaves the title as it is', 'info.insert':'Insert game name', 'info.broadcast':'YouTube stream', 'info.broadcast.none':'No YouTube stream yet. Create or schedule one in YouTube Studio.', 'info.broadcast.pick':'Choose a stream',
  'info.category':'Category', 'info.category.keep':'Empty leaves it as it is', 'info.own':'Different title on {platform}', 'info.own.none':'Use the shared title', 'info.include':'Update {platform}',
  'info.now':'Now', 'info.next':'New', 'info.kick':'Kick can\'t show its current title here.',
  'info.update':'Update {n} channels', 'info.update.1':'Update {platform}', 'info.update.0':'Everything is up to date', 'info.saved':'Saved', 'info.check':'Check channels again',
  'st.checking':'Checking…', 'st.sending':'Updating…', 'st.done':'Updated', 'st.same':'Up to date', 'st.change':'Will change', 'st.off':'Skipped', 'st.offline':'Not connected', 'st.sent':'Sent. Kick can\'t confirm it: check your channel.', 'st.sent.other':'Sent, but not confirmed yet', 'st.field':'{field}: {status}', 'field.title':'Title', 'field.category':'Category',
  'issue.needs_game':'The title uses the game name, but that field is empty.', 'issue.youtube_brackets':'YouTube doesn\'t allow < or >.', 'issue.too_long_title':'The title is too long for {platform}.',

  'ov.intro':'Each overlay is its own transparent browser source. Changes here show up in OBS right away.', 'ov.look':'Style', 'ov.look.all':'Use this style in all overlays', 'ov.lang':'Language on stream', 'ov.lang.all':'Use this language in all overlays', 'ov.lang.both':'Spanish and English', 'ov.backdrop':'Preview on',
  'ov.back.game':'Bright game', 'ov.back.dark':'Dark', 'ov.back.checker':'Checker', 'ov.size':'Source size {w} × {h}', 'ov.url':'Copy for OBS', 'ov.test':'Test on stream',
  'ov.featured':'Featured message', 'ov.featured.about':'The comment you\'re answering, big. Choose it with "Show on stream" in the chat.', 'ov.seconds':'Seconds on screen', 'ov.seconds.hint':'0 keeps it until you hide it', 'ov.align':'Side', 'ov.left':'Left', 'ov.center':'Center', 'ov.right':'Right',
  'ov.chat':'Chat', 'ov.chat.about':'All three chats, or one. Moderated messages disappear at once.', 'ov.chat.one':'Messages from', 'ov.style':'Look', 'ov.cards':'Cards', 'ov.plain':'Text only', 'ov.text':'Text size', 'ov.rows':'Messages at once', 'ov.fade':'Fade after (s)', 'ov.fade.hint':'0 never fades', 'ov.delay':'Hold before showing (s)', 'ov.delay.hint':'Gives you and your bots time to remove a message', 'ov.ignore.hint':'Their messages don’t show in this overlay. Separate names with commas. To hide them from your own chat too, use the chat options in Live', 'ov.commands':'Show !commands', 'ov.events':'Show follows, subs and raids',
  'ov.screen':'Starting, break and ending', 'ov.screen.about':'A card with your text, title and countdown. Put each one in its own OBS scene.', 'ov.es':'Spanish text', 'ov.en':'English text', 'ov.line':'Extra line', 'ov.line.hint':'@yourname, schedule, Discord…', 'ov.info':'Show title and game',
  'ov.poll':'Chat poll', 'ov.poll.about':'One vote across the three chats. Start it from Live › Poll.',
  'obs.add':'Add to OBS', 'obs.scene':'Scene', 'obs.go':'Add', 'obs.go.n':'Add {n}', 'obs.there':'already there', 'obs.use':'Use {w} × {h}', 'obs.fit':'It is {w} × {h} in OBS now', 'obs.onair':'OBS is streaming or recording, and this scene is the one people see.',
  'obs.about':'Each one starts in a spot of its own. In OBS, pick it in Sources and drag it where you want.', 'obs.added':'Added to "{scene}", with examples for 5 minutes. Move them in OBS.', 'obs.added.live':'Added to "{scene}". Move them in OBS. Some stay empty until they have something to show.', 'obs.failed':'OBS: {why}',
  'obs.samples':'Overlays in OBS show examples', 'obs.samples.on':'Show examples in OBS', 'obs.samples.end':'Remove the examples',
  'why.obs_not_found':'it wasn\'t found on this PC. Use Copy for OBS', 'why.obs_off':'turn on Tools › WebSocket Server Settings › Enable WebSocket server', 'why.obs_closed':'it isn\'t open. Open it and try again', 'why.obs_auth':'it rejected its own saved password. Restart OBS and try again', 'why.obs_failed':'it couldn\'t do that. The reason is in kosmik-control.log', 'why.obs_busy':'examples aren\'t shown while it streams or records',
  'ov.help':'With OBS open, Add to OBS creates the source. A new size here changes it there too. To do it by hand: Sources › + › Browser, paste the address and set the width and height shown here.',

  'setup.check':'Connections', 'setup.bot':'Streamer.bot', 'setup.bot.online':'Connected, version {version}', 'setup.bot.offline':'Not open, or its WebSocket server is off (Servers/Clients › WebSocket Server › Start)', 'setup.bot.auth':'Needs its password', 'setup.bot.denied':'Rejected the password', 'setup.bot.connecting':'Connecting…',
  'setup.action':'Streamer.bot action', 'setup.action.ready':'Installed and up to date', 'setup.action.old':'Installed, but its code is from an earlier version. Titles work; sending and moderation don\'t yet.', 'setup.action.missing':'Not installed yet', 'setup.action.multiple':'There is more than one enabled action called Kosmik Control. Keep one.', 'setup.action.denied':'Streamer.bot didn\'t allow it', 'setup.action.silent':'Installed, but it doesn\'t answer. Open its C# code, press Save and Compile, and check that it reports no errors.', 'setup.action.unknown':'Unknown until Streamer.bot is connected',
  'setup.layouts':'Layouts', 'setup.layouts.on':'Connected, {n} layouts', 'setup.layouts.off':'Turned off. Optional: it suggests a preset when you change games.', 'setup.connected':'Connected', 'setup.disconnected':'Not connected in Streamer.bot',
  'setup.steps':'Install or update the action', 'setup.step1':'In Streamer.bot, open Actions. If you already have "Kosmik Control v1", use that one. If not, add an action called "Kosmik Control". Give it no triggers.', 'setup.step2':'Open its Execute C# Code sub-action, or add one. Replace all the code with this.', 'setup.step3':'Press Save and Compile, then Check again here.', 'setup.copy':'Copy the code', 'setup.view':'View it', 'setup.again':'Check again', 'setup.why':'Programs on this PC that can use your Streamer.bot connection could also run this action. Keep the WebSocket server on 127.0.0.1.',
  'setup.address':'Address', 'setup.port':'Port', 'setup.password':'WebSocket password', 'setup.password.hint':'Only needed when Streamer.bot enforces it for everything. Kept in Windows Credential Manager.', 'setup.password.saved':'A password is saved.', 'setup.save':'Save', 'setup.forget':'Forget it', 'setup.advanced':'Address and password',
  'setup.docks':'OBS docks', 'setup.docks.about':'In OBS: Docks › Custom Browser Docks. One dock is enough; the second puts Stream info beside it.', 'setup.dock.live':'Live and stream info', 'setup.dock.info':'Stream info only',

  'ev.follow':'followed', 'ev.subscriber':'subscribed on YouTube', 'ev.sub':'subscribed', 'ev.resub':'has been subscribed for {n} months', 'ev.gift':'gifted {n} subs', 'ev.gift.1':'gifted a sub', 'ev.cheer':'cheered {n} bits', 'ev.kicks':'sent {n} Kicks', 'ev.raid':'raided with {n}', 'ev.reward':'redeemed {label}', 'ev.superchat':'sent {amount}', 'ev.member':'became a member', 'ev.milestone':'has been a member for {n} months', 'ev.tip':'tipped {amount}', 'someone':'Someone',

  'why.disconnected':'Streamer.bot isn\'t connected', 'why.no_action':'the Streamer.bot action isn\'t installed (Setup)', 'why.silent_action':'the Streamer.bot action doesn\'t answer (Setup)', 'why.old_action':'the Streamer.bot action needs the new code (Setup)', 'why.no_reply':'no answer. Check the channel before trying again', 'why.failed':'Streamer.bot couldn\'t do it. Is that account connected?', 'why.refused':'the platform said no', 'why.rejected':'Streamer.bot refused the request', 'why.unsupported':'not possible on this platform', 'why.stale':'it changed since you looked. Check it and press again', 'why.expired':'it took too long. Try again', 'why.too_long':'the message is too long', 'why.gone':'that message is no longer here', 'why.removed':'that message was removed', 'why.no_target':'choose a chat first', 'why.empty':'write something first', 'why.invalid':'that isn\'t valid', 'why.not_saved':'it couldn\'t be saved', 'why.poll_incomplete':'write a question and at least two options', 'why.control_offline':'Kosmik Suite isn\'t running', 'why.unknown':'not confirmed. Check the channel',

  'screen.timer':'Countdown (own overlay)', 'topic.placeholder':'What are we talking about?', 'topic.show':'Show on stream', 'topic.change':'Change it on stream', 'topic.hide':'Take off stream',
  'counter.add':'Add a counter', 'counter.name':'Deaths, wins…', 'counter.less':'One less', 'counter.more':'One more', 'counter.eye':'Show or hide on stream',
  'counter.zero':'Back to zero', 'counter.gone':'Delete counter', 'counter.on':'On stream', 'counter.off':'Hidden', 'wrap.title':'Wrapping up',
  'credits.go':'Roll the credits', 'credits.stop':'Stop the credits', 'credits.on':'Credits are rolling', 'why.no_credits':'nobody to thank yet. Follows, subs, tips and raids of this stream go in', 'cat.chat':'Chat',
  'cat.music':'Music', 'cat.stream':'Stream', 'cat.screens':'Screens', 'ov.song':'Now playing', 'ov.song.about':'What Spotify is playing, with its cover. Needs no login: Windows reports it.',
  'ov.topic':'Topic', 'ov.topic.about':'A question or theme that stays on screen until you take it off. Set it from Live.', 'ov.timer':'Countdown', 'ov.timer.about':'A small countdown for any scene. Start it from Live. It leaves five seconds after reaching zero.', 'ov.title':'Stream title',
  'ov.title.about':'Shows the game and title when the stream starts and whenever you change them.', 'ov.uptime':'Time live', 'ov.uptime.about':'How long this stream has been on. Needs Control open when you go live.', 'ov.clock':'Clock', 'ov.clock.about':'The time on this PC, alone or together with your links.', 'ov.counter':'Counters', 'ov.counter.about':'Deaths, wins or anything you count. Change them from Live with one click.',
  'ov.credits':'Credits', 'ov.credits.about':'Thanks everyone who followed, subscribed, tipped or raided during this stream. Start it from Live.', 'song.now':'Playing: {title}', 'song.none':'Nothing is playing in Spotify right now, so this is a sample.', 'song.none.any':'Nothing is playing right now, so this is a sample.',
  'song.scroll':'Seconds between scrolls of a long name', 'song.scroll.hint':'0 cuts it off with …',
  'song.layout':'Layout', 'song.card':'Card', 'song.compact':'Compact', 'song.cover':'Big cover', 'song.progress':'Show progress',
  'song.tint':'Take the color from the cover', 'song.paused':'When paused', 'song.paused.hide':'Hide after 5 seconds', 'song.paused.keep':'Keep it', 'song.seconds':'Seconds on screen per song',
  'song.seconds.hint':'0 keeps it while it plays', 'song.any':'Also use other players and browsers', 'song.any.hint':'Anything playing on the PC can then show up on stream', 'title.seconds':'Seconds on screen', 'title.seconds.hint':'0 keeps it always',
  'cancel':'Cancel', 'delete':'Delete', 'yes':'Yes', 'no':'No', 'undo':'Undo', 'redo':'Redo', 'undo.can':'"{name}" deleted. Undo brings it back.', 'ov.options':'Options',
  'copy.make':'Duplicate', 'copy.made':'This is a copy. Its design and options are its own.', 'copy.name':'Name of this copy', 'copy.delete':'Delete copy', 'copy.about':'A copy of {name}, with its own design, options and OBS source.', 'copy.shared':'The same in all copies',
  'copy.gone':'"{name}" deleted. If it was in OBS, its source stays there, empty. Undo brings it back.', 'alert.split':'To give raids or tips another design, duplicate this and choose which alerts each one shows.', 'alert.which':'Untick these in the other alerts if both are in the same scene.',
  'part.title':'Pieces', 'part.hint':'Click a piece in the preview, or choose it here.', 'part.name':'Names', 'part.body':'Text', 'part.label':'Label', 'part.titleOf':'Title', 'part.number':'Number', 'part.second':'Small text', 'part.event':'What happened', 'part.icon':'Icons', 'part.badge':'Badges', 'part.art':'Cover', 'part.bar':'Bar',
  'part.hide':'Hide it', 'part.size':'Size', 'part.color':'Color', 'part.weight':'Thickness', 'part.space':'Spacing', 'part.caps':'Capitals', 'part.italic':'Slanted', 'part.reset':'Reset this piece', 'part.contrast':'This color is hard to read on this background.',
  'weight.300':'Light', 'weight.400':'Normal', 'weight.500':'Medium', 'weight.600':'Semibold', 'weight.700':'Bold', 'weight.800':'Extra bold', 'weight.900':'Black', 'caps.upper':'ALL CAPITALS', 'caps.normal':'As written',
  'font.ours':'Included', 'font.pc':'On this PC', 'font.missing':'{name} (not on this PC)',
  'theme.title':'Your themes', 'theme.none':'Save the design of an overlay to use it in others or share it.', 'theme.save':'Save this design', 'theme.new':'My theme', 'theme.name':'Name of the theme', 'theme.update':'Update with this design', 'theme.all':'Use in all overlays', 'theme.export':'Export', 'theme.import':'Import…',
  'theme.bad':'That file isn\'t a theme from Kosmik Suite.', 'theme.in':'Theme added. Click it to use it.', 'theme.fonts':'Theme added. These fonts aren\'t on this PC: {names}', 'theme.css':'This theme has its own CSS', 'theme.css.about':'CSS can move, hide or change anything in an overlay. Bring it in only if you trust where the file came from.', 'theme.css.yes':'Import with CSS', 'theme.css.no':'Import without CSS',
  'fit.cut':'Part of it is outside the source and won\'t be seen.', 'fit.make':'Make room',
  'css.title':'Your own CSS', 'css.about':'Only for this overlay, on top of everything else. Pictures from other sites don\'t load.', 'css.panel':'Background',
  'clock.links':'Your links', 'clock.alone':'Only the clock', 'clock.beside':'Next to the clock, one at a time', 'clock.turns':'Taking turns with the clock', 'clock.links.hint':'The same list as the Links overlay. A change here shows there too.',
  'clock.every':'Seconds of clock before each link', 'clock.hours':'Hours', 'clock.seconds':'Show seconds', 'clock.date':'Show the date', 'clock.label':'Text above the time',
  'uptime.label':'Show "Live"', 'timer.es':'Spanish label', 'timer.en':'English label', 'pos.title':'Position and size', 'pos.scale':'Size',
  'pos.fit':'Fit', 'pos.real':'Actual size', 'pos.preview':'Preview', 'style.colors':'Colors and font', 'style.shape':'Shape', 'style.same':'Use these colors, shape and motion in all overlays',
  'style.text':'Text', 'style.panel2':'Second color', 'style.angle':'Direction', 'style.border':'Border', 'style.borderColor':'Border color', 'style.shadow':'Shadow', 'style.pad':'Inner space', 'style.outline':'Text outline', 'style.outlineColor':'Outline color', 'style.tilt':'Tilt',
  'style.enter':'Comes in', 'style.speed':'Duration', 'style.idle':'While shown', 'style.play':'Play it', 'style.auto.hint':'Leave it to the look', 'idle.float':'Floats', 'idle.sway':'Sways', 'idle.pulse':'Breathes', 'motion.down':'From above', 'motion.left':'From the left', 'motion.right':'From the right', 'motion.flip':'Flip',
  'pos.width':'Source width', 'pos.height':'Source height', 'pos.size.hint':'Leave them empty for the usual size.',
  'style.accent':'Accent', 'style.panel':'Background', 'style.opacity':'Opacity', 'style.radius':'Corners',
  'style.font':'Font', 'style.frame':'Frame', 'style.motion':'Animation', 'style.auto':'Auto', 'style.reset':'Reset colors, shape and motion',
  'style.hint':'Text and accents are adjusted when a color would be hard to read.', 'frame.none':'None', 'frame.outline':'Outline', 'frame.shadow':'Shadow',
  'frame.hard':'Hard shadow', 'motion.off':'None', 'motion.fade':'Fade', 'motion.slide':'From below', 'motion.pop':'Pop',
  'cat.support':'Support', 'ov.alert':'Alerts', 'ov.alert.about':'Follows, subs, raids and tips from the three platforms, one at a time in the same style. If Streamer.bot or another program already shows alerts, use only one of them.',
  'ov.goal':'Goals', 'ov.goal.about':'Followers, subs or anything else, with a bar that fills by itself. Set where it starts.', 'ov.latest':'Latest names', 'ov.latest.about':'Who followed, subscribed or supported last, from any platform.',
  'ov.viewers':'Viewers', 'ov.viewers.about':'How many people are watching, added up and per platform.', 'ov.links':'Links', 'ov.links.about':'Your Discord, networks or a message, taking turns or all at once.',
  'ov.camera':'Camera frame', 'ov.camera.about':'A frame in the same style with an empty middle. Put it above your camera in OBS.', 'ov.emotes':'Emote rain', 'ov.emotes.about':'The emotes people write float up the screen, 7TV, BTTV and FFZ included.', 'ov.sheet':'Side panel',
  'layout.card':'Card', 'layout.bar':'Lower third', 'layout.wide':'Wide', 'layout.row':'Side by side', 'layout.column':'List', 'layout.versus':'Scoreboard', 'layout.split':'Text left, time right', 'layout.roll':'Rolling', 'layout.pages':'Pages', 'layout.list':'All together', 'layout.turns':'One at a time',
  'counter.versus.hint':'The scoreboard needs exactly two visible counters.', 'kind.follow':'Follows', 'kind.sub':'Subs, gifts and members', 'kind.support':'Bits, Kicks, Super Chats and tips', 'kind.raid':'Raids', 'kind.reward':'Channel points',
  'alert.test':'Try one on stream', 'alert.test.hint':'Shows up wherever this overlay is in OBS. It isn\'t counted anywhere.', 'alert.text':'Show what they wrote', 'alert.sound':'Sound', 'alert.volume':'Volume', 'alert.listen':'Listen', 'alert.sound.hint':'It plays from OBS, and only when the overlay is in the scene on stream.',
  'sound.none':'No sound', 'sound.chime':'Chime', 'sound.pop':'Pop', 'sound.arcade':'Arcade', 'goal.follow':'Followers', 'goal.sub':'Subs', 'goal.custom':'Another one', 'goal.name':'Name', 'goal.value':'Now', 'goal.target':'Goal',
  'goal.fresh':'Start from zero every stream', 'goal.fresh.hint':'Renewed subs count too then', 'latest.hint':'A platform with nobody yet stays out. The names are kept between streams.', 'viewers.each':'Each platform too',
  'links.add':'Add a link', 'links.kind':'Kind', 'links.what':'What it says', 'links.gone':'Remove', 'links.text':'Text only', 'links.seconds':'Seconds for each one', 'links.rest':'Pause between rounds (s)', 'links.rest.hint':'0 never leaves the screen',
  'camera.shape':'Shape', 'camera.wide':'Wide 16:9', 'camera.classic':'Classic 4:3', 'camera.square':'Square', 'camera.tall':'Tall 9:16', 'camera.round':'Round', 'camera.name':'Name', 'camera.hint':'For the round one, give your camera a circle mask in OBS.',
  'emotes.when':'They appear', 'emotes.all':'With every message', 'emotes.combo':'When three people send the same one', 'emotes.size':'Size', 'emotes.limit':'At once, at most',
  'act.alert':'Show alert again', 'done.alert':'It goes next', 'tool.alerts.off':'Pause alerts', 'tool.alerts.on':'Resume alerts', 'ban.alert':'Alert: {name}', 'ban.alerts.paused':'Alerts are paused', 'ban.alerts.more':'{n} waiting', 'ban.skip':'Skip', 'ban.resume':'Resume', 'ban.empty':'Drop the rest',
  'ev.others':'and {n} more followed', 'ev.others.1':'and 1 more followed',
  'ov.pick':'Overlay'
};
const ES = {
  'tab.live':'En vivo', 'tab.info':'Título y juego', 'tab.overlays':'Overlays', 'tab.setup':'Configurar',
  'look':'Apariencia', 'language':'Idioma', 'close':'Cerrar', 'copy':'Copiar', 'copied':'Copiado', 'copy.failed':'No se pudo copiar',
  'offline.control':'Kosmik Suite no está abierto. Esta página vuelve cuando arranque.',

  'chip.live':'en vivo', 'chip.ready':'chat conectado', 'chip.off':'sin conexión', 'chip.unknown':'sin datos', 'chip.viewers':'{n} mirando', 'chip.quiet':'último mensaje hace {time}', 'chip.stale':'el número de espectadores es viejo',

  'filter.reply':'Para responder', 'filter.search':'Buscar', 'filter.settings':'Ajustes del chat', 'filter.any':'Todos los chats',
  'set.time':'Hora', 'set.badges':'Insignias', 'set.compact':'Compacto', 'set.events':'Actividad también acá', 'set.size':'Tamaño del texto',
  'set.highlight':'Resaltar una palabra', 'set.ignore':'Ignorar personas', 'set.ignore.hint':'bot1, bot2', 'set.commands':'Ocultar !comandos', 'set.clear':'Limpiar el chat acá',
  'chip.off.why':'Streamer.bot no está conectado a este chat', 'chip.hide':'clic para ocultarlo', 'chip.show':'oculto, clic para mostrarlo',
  'chat.which':'Chats a la vista', 'chat.all':'Todos los chats', 'chat.only':'Solo {list}', 'chat.hidden':'Oculto: {list}', 'chat.reply':'Solo lo que espera respuesta', 'chat.search':'Solo con "{text}"', 'chat.everything':'Mostrar todo',
  'pane.show':'Paneles a la vista', 'pane.chat':'Chat', 'pane.activity':'Actividad', 'pane.info':'Título y juego', 'pane.tools':'Herramientas', 'pane.on':'Clic para ocultar este panel', 'pane.off':'Clic para mostrar este panel', 'pane.hide':'Ocultar este panel', 'pane.reset':'Restablecer paneles',
  'pane.move':'Arrastrá para mover este panel. También con las flechas del teclado.', 'pane.size':'Arrastrá para cambiar el tamaño. Doble clic para igualarlos.', 'pane.split':'Arrastrá para cambiar el tamaño',
  'empty.live':'Todavía no hay mensajes.', 'empty.filtered':'Nada coincide con lo que elegiste ver.', 'empty.reply':'Nadie está esperando respuesta.', 'empty.events':'Acá aparecen follows, subs, raids y donaciones.', 'empty.bot':'El chat aparece cuando arranca Streamer.bot.',
  'jump':'Volver al vivo', 'jump.n':'Volver al vivo · {n} nuevos',
  'first':'nuevo', 'actions':'Acciones', 'deleted':'borrado', 'banned':'silenciado o baneado', 'cleared':'chat limpiado', 'hidden':'oculto en el stream',

  'act.reply':'Responder', 'act.show':'Mostrar en stream', 'act.done':'Listo', 'act.undone':'Pendiente', 'act.hide':'Ocultar en stream', 'act.delete':'Borrar', 'act.timeout':'Silenciar 10 min', 'act.ban':'Banear', 'act.ban.sure':'¿Banear a {name}?', 'act.shoutout':'Shoutout', 'act.thanked':'Agradecido',
  'done.delete':'Mensaje borrado', 'done.timeout':'{name} quedó silenciado por 10 minutos', 'done.ban':'{name} quedó baneado', 'done.hide':'Oculto en el stream', 'done.shoutout':'Shoutout enviado a {name}',
  'failed.action':'No se hizo: {why}', 'done.clear':'Se limpió solo acá. La actividad y el chat del stream quedan como estaban.',
  'info.delete.sure':'¿Borrar «{name}»?', 'info.kept':'No se cambió nada: {why}', 'info.update.fix':'Primero corregí el título', 'st.issue':'Revisá el título', 'st.partial':'Categoría actualizada. El título no se envió.',
  'ov.range':'Va de {min} a {max}', 'ov.resize.failed':'OBS no tomó el tamaño nuevo. Poné {w} × {h} en la fuente, o volvé a cambiar el tamaño.', 'obs.own':'En OBS su fuente mide {w} × {h}, cambiada a mano.', 'obs.own.scale':'Está estirada al {x}% × {y}%.', 'obs.reset':'Volver al tamaño normal en OBS', 'obs.reset.done':'Listo. Quedó en el mismo lugar.',
  'failed.moderate':'Oculto en el stream, pero {platform} no lo hizo: {why}',

  'send.to':'Enviar a', 'send.placeholder':'Escribir en {where}', 'send.placeholder.none':'Elegí un chat', 'send.reply':'Respondiendo a {name}', 'send.button':'Enviar', 'send.cancel':'Cancelar respuesta',
  'send.links':'Twitch no quiere que mandes a sus espectadores a un stream en otro lado. ¿Destildás Twitch para este link?', 'send.long':'{platform} permite {n} caracteres',
  'sent':'Enviado', 'sent.partial':'{platform}: {why}',

  'tool.moment':'Momento', 'tool.poll':'Encuesta', 'tool.clock':'Timer', 'tool.timer':'Cuenta atrás', 'tool.hide':'Ocultar chat', 'tool.show':'Mostrar chat', 'tool.more':'Más',
  'moment.saved':'Momento guardado', 'moment.marker':'con marcador en Twitch', 'moment.clip':'y un clip', 'moment.local':'solo acá: {why}', 'moment.list':'Momentos', 'moment.none':'Tocá Momento cuando pase algo bueno. Guarda la hora acá y, si se puede, un marcador y un clip en Twitch.', 'moment.copy':'Copiar lista', 'moment.clear':'Borrar todos', 'moment.clear.sure':'¿Borrar todos?', 'moment.clips':'Hacer también un clip en Twitch', 'moment.open':'clip',
  'poll.question':'Pregunta', 'poll.option':'Opción {n}', 'poll.start':'Empezar encuesta', 'poll.end':'Terminar ya', 'poll.hide':'Ocultar', 'poll.hint':'La gente escribe el número en cualquiera de los tres chats. Un voto por cuenta; vale el último.', 'poll.open':'Encuesta abierta', 'poll.closing':'Últimos votos', 'poll.done':'Encuesta cerrada', 'poll.votes':'{n} votos', 'poll.seconds':'{n} s',
  'timer.screen':'Pantalla', 'timer.minutes':'{n} min', 'timer.add':'+1 min', 'timer.clear':'Parar', 'timer.hint':'Cuenta atrás en ese overlay. El texto se cambia en Overlays.', 
  'screen.starting':'Ya arrancamos', 'screen.brb':'Ya vuelvo', 'screen.ending':'Cierre',
  'twitch.ad':'Pasar anuncios en Twitch', 'twitch.raid':'Raid en Twitch', 'twitch.raid.name':'Nombre del canal', 'twitch.raid.go':'Raidear', 'twitch.raid.sure':'¿Raidear a {name}?', 'twitch.raid.cancel':'Cancelar raid', 'twitch.ad.sure':'¿Pasar {n} s?', 'done.ad':'Anuncios en curso', 'done.raid':'Raid a {name} en marcha', 'done.unraid':'Raid cancelado', 'raid.others':'El raid solo mueve a los de Twitch. Kick y YouTube siguen mirando hasta que cortes.',

  'ban.suggest':'Estás en {name}. ¿Actualizar {where}?', 'ban.suggest.new':'Estás en {name}. Todavía no tiene preset.', 'ban.update':'Actualizar', 'ban.later':'Ahora no', 'ban.setup':'Armarlo', 'ban.updating':'Actualizando {name}…',
  'ban.raid':'{name} está raideando con {n}', 'ban.featured':'En stream: {name}', 'ban.pin':'Dejar', 'ban.hide':'Ocultar', 'ban.ad':'Anuncios en Twitch: faltan {time}', 'ban.chat':'El chat está oculto en el stream', 'ban.dropped':'Se desconectó el chat de {platform}. Streamer.bot está reconectando.', 'ban.broadcast':'Hay más de un stream de YouTube listo.', 'ban.choose':'Elegir',
  'ban.offline':'Streamer.bot no está abierto.', 'ban.auth':'Streamer.bot pide su contraseña.', 'ban.denied':'Streamer.bot rechazó la contraseña.', 'ban.action':'El chat funciona. Para enviar, moderar y cambiar títulos, terminá la configuración.', 'ban.old':'Los botones nuevos necesitan el código actualizado en Streamer.bot.', 'ban.open':'Configurar',
  'now':'En tus canales', 'now.none':'Todavía no se sabe',

  'info.preset':'Preset', 'info.manual':'Sin preset', 'info.active':'{name} · jugando ahora', 'info.new':'Nuevo', 'info.new.name':'Preset nuevo', 'info.name':'Nombre del preset', 'info.delete':'Borrar preset',
  'info.game':'Juego o tema', 'info.title':'Título', 'info.title.hint':'Vacío: deja el título como está', 'info.insert':'Insertar nombre del juego', 'info.broadcast':'Stream de YouTube', 'info.broadcast.none':'Todavía no hay stream en YouTube. Crealo o programalo en YouTube Studio.', 'info.broadcast.pick':'Elegí un stream',
  'info.category':'Categoría', 'info.category.keep':'Vacío: la deja como está', 'info.own':'Otro título en {platform}', 'info.own.none':'Usar el título compartido', 'info.include':'Actualizar {platform}',
  'info.now':'Ahora', 'info.next':'Nuevo', 'info.kick':'Kick no deja ver acá su título actual.',
  'info.update':'Actualizar {n} canales', 'info.update.1':'Actualizar {platform}', 'info.update.0':'Está todo al día', 'info.saved':'Guardado', 'info.check':'Volver a mirar los canales',
  'st.checking':'Mirando…', 'st.sending':'Actualizando…', 'st.done':'Actualizado', 'st.same':'Al día', 'st.change':'Va a cambiar', 'st.off':'Salteado', 'st.offline':'Sin conexión', 'st.sent':'Enviado. Kick no lo puede confirmar: mirá tu canal.', 'st.sent.other':'Enviado, todavía sin confirmar', 'st.field':'{field}: {status}', 'field.title':'Título', 'field.category':'Categoría',
  'issue.needs_game':'El título usa el nombre del juego, pero ese campo está vacío.', 'issue.youtube_brackets':'YouTube no permite < ni >.', 'issue.too_long_title':'El título es demasiado largo para {platform}.',

  'ov.intro':'Cada overlay es una fuente de navegador transparente. Lo que cambies acá se ve en OBS al instante.', 'ov.look':'Estilo', 'ov.look.all':'Usar este estilo en todos los overlays', 'ov.lang':'Idioma en el stream', 'ov.lang.all':'Usar este idioma en todos los overlays', 'ov.lang.both':'Español e inglés', 'ov.backdrop':'Vista previa sobre',
  'ov.back.game':'Juego claro', 'ov.back.dark':'Oscuro', 'ov.back.checker':'Cuadros', 'ov.size':'Tamaño de la fuente {w} × {h}', 'ov.url':'Copiar para OBS', 'ov.test':'Probar en el stream',
  'ov.featured':'Mensaje destacado', 'ov.featured.about':'El comentario que estás respondiendo, en grande. Se elige con "Mostrar en stream" en el chat.', 'ov.seconds':'Segundos en pantalla', 'ov.seconds.hint':'0: queda hasta que lo ocultes', 'ov.align':'Lado', 'ov.left':'Izquierda', 'ov.center':'Centro', 'ov.right':'Derecha',
  'ov.chat':'Chat', 'ov.chat.about':'Los tres chats, o uno solo. Los mensajes moderados desaparecen al instante.', 'ov.chat.one':'Mensajes de', 'ov.style':'Aspecto', 'ov.cards':'Tarjetas', 'ov.plain':'Solo texto', 'ov.text':'Tamaño del texto', 'ov.rows':'Mensajes a la vez', 'ov.fade':'Desaparece a los (s)', 'ov.fade.hint':'0: no desaparece', 'ov.delay':'Espera antes de mostrar (s)', 'ov.delay.hint':'Te da tiempo a vos y a tus bots para borrar un mensaje', 'ov.ignore.hint':'Sus mensajes no salen en este overlay. Separá los nombres con comas. Para ocultarlos también en tu chat, usá las opciones del chat en En vivo', 'ov.commands':'Mostrar !comandos', 'ov.events':'Mostrar follows, subs y raids',
  'ov.screen':'Inicio, pausa y cierre', 'ov.screen.about':'Una tarjeta con tu texto, título y cuenta atrás. Poné cada una en su propia escena de OBS.', 'ov.es':'Texto en español', 'ov.en':'Texto en inglés', 'ov.line':'Línea extra', 'ov.line.hint':'@tunombre, horarios, Discord…', 'ov.info':'Mostrar título y juego',
  'ov.poll':'Encuesta del chat', 'ov.poll.about':'Una sola votación en los tres chats. Se empieza desde En vivo › Encuesta.',
  'obs.add':'Agregar a OBS', 'obs.scene':'Escena', 'obs.go':'Agregar', 'obs.go.n':'Agregar {n}', 'obs.there':'ya está', 'obs.use':'Usar {w} × {h}', 'obs.fit':'Ahora en OBS mide {w} × {h}', 'obs.onair':'OBS está transmitiendo o grabando, y esta escena es la que se ve.',
  'obs.about':'Cada uno arranca en un lugar propio. En OBS, elegilo en Fuentes y arrastralo a donde quieras.', 'obs.added':'Agregado a "{scene}", con ejemplos por 5 minutos. Acomodalo en OBS.', 'obs.added.live':'Agregado a "{scene}". Acomodalo en OBS. Algunos quedan vacíos hasta que tengan algo para mostrar.', 'obs.failed':'OBS: {why}',
  'obs.samples':'Los overlays en OBS muestran ejemplos', 'obs.samples.on':'Mostrar ejemplos en OBS', 'obs.samples.end':'Quitar los ejemplos',
  'why.obs_not_found':'no lo encontré en esta PC. Usá Copiar para OBS', 'why.obs_off':'activá Herramientas › Configuración del servidor WebSocket › Habilitar servidor WebSocket', 'why.obs_closed':'no está abierto. Abrilo y probá de nuevo', 'why.obs_auth':'rechazó su propia contraseña guardada. Reiniciá OBS y probá de nuevo', 'why.obs_failed':'no pudo hacerlo. El motivo está en kosmik-control.log', 'why.obs_busy':'no se muestran ejemplos mientras transmite o graba',
  'ov.help':'Con OBS abierto, Agregar a OBS crea la fuente. Si cambiás el tamaño acá, también cambia allá. A mano: Fuentes › + › Navegador, pegá la dirección y poné el ancho y alto que figuran acá.',

  'setup.check':'Conexiones', 'setup.bot':'Streamer.bot', 'setup.bot.online':'Conectado, versión {version}', 'setup.bot.offline':'No está abierto, o su servidor WebSocket está apagado (Servers/Clients › WebSocket Server › Start)', 'setup.bot.auth':'Pide su contraseña', 'setup.bot.denied':'Rechazó la contraseña', 'setup.bot.connecting':'Conectando…',
  'setup.action':'Acción de Streamer.bot', 'setup.action.ready':'Instalada y al día', 'setup.action.old':'Instalada, pero con código de una versión anterior. Los títulos andan; enviar y moderar, todavía no.', 'setup.action.missing':'Todavía no está instalada', 'setup.action.multiple':'Hay más de una acción activa llamada Kosmik Control. Dejá una sola.', 'setup.action.denied':'Streamer.bot no lo permitió', 'setup.action.silent':'Instalada, pero no responde. Abrí su código C#, tocá Save and Compile y fijate que no marque errores.', 'setup.action.unknown':'No se sabe hasta conectar Streamer.bot',
  'setup.layouts':'Layouts', 'setup.layouts.on':'Conectado, {n} layouts', 'setup.layouts.off':'Está apagado. Es opcional: sugiere un preset cuando cambiás de juego.', 'setup.connected':'Conectado', 'setup.disconnected':'Sin conectar en Streamer.bot',
  'setup.steps':'Instalar o actualizar la acción', 'setup.step1':'En Streamer.bot, abrí Actions. Si ya tenés "Kosmik Control v1", usá esa. Si no, agregá una acción llamada "Kosmik Control". No le pongas triggers.', 'setup.step2':'Abrí su sub-acción Execute C# Code, o agregá una. Reemplazá todo el código por este.', 'setup.step3':'Tocá Save and Compile y después Volver a comprobar acá.', 'setup.copy':'Copiar el código', 'setup.view':'Verlo', 'setup.again':'Volver a comprobar', 'setup.why':'Los programas de esta PC que puedan usar tu conexión de Streamer.bot también podrían correr esta acción. Dejá el servidor WebSocket en 127.0.0.1.',
  'setup.address':'Dirección', 'setup.port':'Puerto', 'setup.password':'Contraseña del WebSocket', 'setup.password.hint':'Solo hace falta si Streamer.bot la exige para todo. Se guarda en el Administrador de credenciales de Windows.', 'setup.password.saved':'Hay una contraseña guardada.', 'setup.save':'Guardar', 'setup.forget':'Olvidarla', 'setup.advanced':'Dirección y contraseña',
  'setup.docks':'Docks de OBS', 'setup.docks.about':'En OBS: Paneles › Paneles personalizados de navegador. Con uno alcanza; el segundo pone Título y juego al lado.', 'setup.dock.live':'En vivo, título y juego', 'setup.dock.info':'Solo título y juego',

  'ev.follow':'te sigue', 'ev.subscriber':'se suscribió en YouTube', 'ev.sub':'se suscribió', 'ev.resub':'lleva {n} meses suscripto', 'ev.gift':'regaló {n} subs', 'ev.gift.1':'regaló una sub', 'ev.cheer':'mandó {n} bits', 'ev.kicks':'mandó {n} Kicks', 'ev.raid':'raideó con {n}', 'ev.reward':'canjeó {label}', 'ev.superchat':'mandó {amount}', 'ev.member':'se hizo miembro', 'ev.milestone':'es miembro hace {n} meses', 'ev.tip':'donó {amount}', 'someone':'Alguien',

  'why.disconnected':'Streamer.bot no está conectado', 'why.no_action':'falta instalar la acción de Streamer.bot (Configurar)', 'why.silent_action':'la acción de Streamer.bot no responde (Configurar)', 'why.old_action':'la acción de Streamer.bot necesita el código nuevo (Configurar)', 'why.no_reply':'no respondió. Mirá el canal antes de repetir', 'why.failed':'Streamer.bot no pudo. ¿Está conectada esa cuenta?', 'why.refused':'la plataforma dijo que no', 'why.rejected':'Streamer.bot rechazó el pedido', 'why.unsupported':'no se puede en esta plataforma', 'why.stale':'cambió desde que lo miraste. Revisalo y tocá de nuevo', 'why.expired':'tardó demasiado. Probá de nuevo', 'why.too_long':'el mensaje es muy largo', 'why.gone':'ese mensaje ya no está', 'why.removed':'ese mensaje fue borrado', 'why.no_target':'elegí un chat primero', 'why.empty':'escribí algo primero', 'why.invalid':'eso no es válido', 'why.not_saved':'no se pudo guardar', 'why.poll_incomplete':'escribí una pregunta y al menos dos opciones', 'why.control_offline':'Kosmik Suite no está abierto', 'why.unknown':'sin confirmar. Mirá el canal',

  'screen.timer':'Cuenta atrás (overlay propio)', 'topic.placeholder':'¿De qué estamos hablando?', 'topic.show':'Mostrar en stream', 'topic.change':'Cambiarlo en stream', 'topic.hide':'Sacar del stream',
  'counter.add':'Agregar contador', 'counter.name':'Muertes, wins…', 'counter.less':'Uno menos', 'counter.more':'Uno más', 'counter.eye':'Mostrar u ocultar en stream',
  'counter.zero':'Volver a cero', 'counter.gone':'Borrar contador', 'counter.on':'En stream', 'counter.off':'Oculto', 'wrap.title':'Para cerrar',
  'credits.go':'Pasar los créditos', 'credits.stop':'Cortar los créditos', 'credits.on':'Están pasando los créditos', 'why.no_credits':'todavía no hay a quién agradecer. Entran los follows, subs, donaciones y raids de este stream', 'cat.chat':'Chat',
  'cat.music':'Música', 'cat.stream':'En vivo', 'cat.screens':'Pantallas', 'ov.song':'Sonando ahora', 'ov.song.about':'Lo que suena en Spotify, con su tapa. No hace falta iniciar sesión: lo informa Windows.',
  'ov.topic':'Tema', 'ov.topic.about':'Una pregunta o tema que queda en pantalla hasta que lo saques. Se pone desde En vivo.', 'ov.timer':'Cuenta atrás', 'ov.timer.about':'Una cuenta atrás chica para cualquier escena. Se empieza desde En vivo. Se va cinco segundos después de llegar a cero.', 'ov.title':'Título del stream',
  'ov.title.about':'Muestra el juego y el título al arrancar y cada vez que los cambiás.', 'ov.uptime':'Tiempo en vivo', 'ov.uptime.about':'Cuánto hace que arrancó el stream. Control tiene que estar abierto cuando salís en vivo.', 'ov.clock':'Reloj', 'ov.clock.about':'La hora de esta PC, sola o junto con tus enlaces.', 'ov.counter':'Contadores', 'ov.counter.about':'Muertes, wins o lo que quieras contar. Se cambian desde En vivo con un clic.',
  'ov.credits':'Créditos', 'ov.credits.about':'Agradece a quienes siguieron, se suscribieron, donaron o raidearon en este stream. Se pasan desde En vivo.', 'song.now':'Suena: {title}', 'song.none':'Ahora no suena nada en Spotify, así que esto es un ejemplo.', 'song.none.any':'Ahora no suena nada, así que esto es un ejemplo.',
  'song.scroll':'Segundos entre pasadas de un nombre largo', 'song.scroll.hint':'0: se corta con …',
  'song.layout':'Formato', 'song.card':'Tarjeta', 'song.compact':'Compacto', 'song.cover':'Tapa grande', 'song.progress':'Mostrar el progreso',
  'song.tint':'Tomar el color de la tapa', 'song.paused':'En pausa', 'song.paused.hide':'Ocultar a los 5 segundos', 'song.paused.keep':'Dejarlo', 'song.seconds':'Segundos en pantalla por canción',
  'song.seconds.hint':'0: queda mientras suene', 'song.any':'Usar también otros reproductores y navegadores', 'song.any.hint':'Cualquier cosa que suene en la PC puede aparecer en el stream', 'title.seconds':'Segundos en pantalla', 'title.seconds.hint':'0: queda siempre',
  'cancel':'Cancelar', 'delete':'Eliminar', 'yes':'Sí', 'no':'No', 'undo':'Deshacer', 'redo':'Rehacer', 'undo.can':'Se eliminó "{name}". Deshacer lo recupera.', 'ov.options':'Opciones',
  'copy.make':'Duplicar', 'copy.made':'Esta es una copia. Su diseño y sus opciones son propios.', 'copy.name':'Nombre de esta copia', 'copy.delete':'Eliminar copia', 'copy.about':'Una copia de {name}, con diseño, opciones y fuente de OBS propios.', 'copy.shared':'Es igual en todas las copias',
  'copy.gone':'Se eliminó "{name}". Si estaba en OBS, su fuente queda ahí, vacía. Deshacer la recupera.', 'alert.split':'Para darles otro diseño a los raids o las donaciones, duplicá este y elegí qué alertas muestra cada uno.', 'alert.which':'Destildá estas en las otras alertas si las dos están en la misma escena.',
  'part.title':'Piezas', 'part.hint':'Hacé clic en una pieza de la vista previa, o elegila acá.', 'part.name':'Nombres', 'part.body':'Texto', 'part.label':'Etiqueta', 'part.titleOf':'Título', 'part.number':'Número', 'part.second':'Texto chico', 'part.event':'Qué pasó', 'part.icon':'Íconos', 'part.badge':'Insignias', 'part.art':'Tapa', 'part.bar':'Barra',
  'part.hide':'Ocultar', 'part.size':'Tamaño', 'part.color':'Color', 'part.weight':'Grosor', 'part.space':'Espaciado', 'part.caps':'Mayúsculas', 'part.italic':'Inclinada', 'part.reset':'Restablecer esta pieza', 'part.contrast':'Este color se lee mal sobre este fondo.',
  'weight.300':'Fina', 'weight.400':'Normal', 'weight.500':'Media', 'weight.600':'Seminegrita', 'weight.700':'Negrita', 'weight.800':'Extra negrita', 'weight.900':'La más gruesa', 'caps.upper':'TODO EN MAYÚSCULAS', 'caps.normal':'Como está escrito',
  'font.ours':'Incluidas', 'font.pc':'En esta PC', 'font.missing':'{name} (no está en esta PC)',
  'theme.title':'Tus temas', 'theme.none':'Guardá el diseño de un overlay para usarlo en otros o compartirlo.', 'theme.save':'Guardar este diseño', 'theme.new':'Mi tema', 'theme.name':'Nombre del tema', 'theme.update':'Actualizar con este diseño', 'theme.all':'Usar en todos los overlays', 'theme.export':'Exportar', 'theme.import':'Importar…',
  'theme.bad':'Ese archivo no es un tema de Kosmik Suite.', 'theme.in':'Tema agregado. Hacé clic para usarlo.', 'theme.fonts':'Tema agregado. Estas letras no están en esta PC: {names}', 'theme.css':'Este tema trae su propio CSS', 'theme.css.about':'El CSS puede mover, ocultar o cambiar cualquier cosa de un overlay. Importalo solo si confiás en de dónde salió el archivo.', 'theme.css.yes':'Importar con CSS', 'theme.css.no':'Importar sin CSS',
  'fit.cut':'Una parte queda fuera de la fuente y no se va a ver.', 'fit.make':'Hacer lugar',
  'css.title':'Tu propio CSS', 'css.about':'Solo para este overlay, por encima de todo lo demás. Las imágenes de otros sitios no se cargan.', 'css.panel':'Fondo',
  'clock.links':'Tus enlaces', 'clock.alone':'Solo el reloj', 'clock.beside':'Al lado del reloj, de a uno', 'clock.turns':'Por turnos con el reloj', 'clock.links.hint':'Es la misma lista del overlay Enlaces. Lo que cambies acá también cambia allá.',
  'clock.every':'Segundos de reloj antes de cada enlace', 'clock.hours':'Hora', 'clock.seconds':'Mostrar segundos', 'clock.date':'Mostrar la fecha', 'clock.label':'Texto arriba de la hora',
  'uptime.label':'Mostrar "En vivo"', 'timer.es':'Texto en español', 'timer.en':'Texto en inglés', 'pos.title':'Posición y tamaño', 'pos.scale':'Tamaño',
  'pos.fit':'Ajustar', 'pos.real':'Tamaño real', 'pos.preview':'Vista previa', 'style.colors':'Colores y letra', 'style.shape':'Forma', 'style.same':'Usar estos colores, forma y movimiento en todos los overlays',
  'style.text':'Texto', 'style.panel2':'Segundo color', 'style.angle':'Dirección', 'style.border':'Borde', 'style.borderColor':'Color del borde', 'style.shadow':'Sombra', 'style.pad':'Espacio interior', 'style.outline':'Contorno del texto', 'style.outlineColor':'Color del contorno', 'style.tilt':'Inclinación',
  'style.enter':'Entra', 'style.speed':'Duración', 'style.idle':'Mientras se ve', 'style.play':'Ver', 'style.auto.hint':'Que lo decida el estilo', 'idle.float':'Flota', 'idle.sway':'Se balancea', 'idle.pulse':'Respira', 'motion.down':'Desde arriba', 'motion.left':'Desde la izquierda', 'motion.right':'Desde la derecha', 'motion.flip':'Giro',
  'pos.width':'Ancho de la fuente', 'pos.height':'Alto de la fuente', 'pos.size.hint':'Vacíos, usan el tamaño de siempre.',
  'style.accent':'Acento', 'style.panel':'Fondo', 'style.opacity':'Opacidad', 'style.radius':'Esquinas',
  'style.font':'Letra', 'style.frame':'Marco', 'style.motion':'Animación', 'style.auto':'Auto', 'style.reset':'Restablecer colores, forma y movimiento',
  'style.hint':'El texto y el acento se ajustan si un color se leería mal.', 'frame.none':'Sin marco', 'frame.outline':'Línea', 'frame.shadow':'Sombra',
  'frame.hard':'Sombra dura', 'motion.off':'Ninguna', 'motion.fade':'Aparecer', 'motion.slide':'Desde abajo', 'motion.pop':'Rebote',
  'cat.support':'Apoyo', 'ov.alert':'Alertas', 'ov.alert.about':'Follows, subs, raids y donaciones de las tres plataformas, de a una y con el mismo estilo. Si Streamer.bot u otro programa ya muestra alertas, usá uno solo.',
  'ov.goal':'Metas', 'ov.goal.about':'Seguidores, subs o lo que quieras, con una barra que se llena sola. Poné desde cuánto arranca.', 'ov.latest':'Últimos nombres', 'ov.latest.about':'Quién siguió, se suscribió o apoyó último, en cualquier plataforma.',
  'ov.viewers':'Espectadores', 'ov.viewers.about':'Cuánta gente está mirando, sumada y por plataforma.', 'ov.links':'Enlaces', 'ov.links.about':'Tu Discord, tus redes o un mensaje, por turnos o todos juntos.',
  'ov.camera':'Marco de cámara', 'ov.camera.about':'Un marco del mismo estilo con el centro vacío. Va por encima de tu cámara en OBS.', 'ov.emotes':'Lluvia de emotes', 'ov.emotes.about':'Los emotes que escribe la gente suben por la pantalla, también los de 7TV, BTTV y FFZ.', 'ov.sheet':'Panel lateral',
  'layout.card':'Tarjeta', 'layout.bar':'Franja inferior', 'layout.wide':'Ancha', 'layout.row':'Uno al lado del otro', 'layout.column':'Lista', 'layout.versus':'Marcador', 'layout.split':'Texto a la izquierda, tiempo a la derecha', 'layout.roll':'Rodando', 'layout.pages':'Por páginas', 'layout.list':'Todos juntos', 'layout.turns':'De a uno',
  'counter.versus.hint':'El marcador necesita exactamente dos contadores visibles.', 'kind.follow':'Follows', 'kind.sub':'Subs, regalos y miembros', 'kind.support':'Bits, Kicks, Super Chats y donaciones', 'kind.raid':'Raids', 'kind.reward':'Puntos del canal',
  'alert.test':'Probá una en el stream', 'alert.test.hint':'Aparece donde esté este overlay en OBS. No suma en ningún lado.', 'alert.text':'Mostrar lo que escribieron', 'alert.sound':'Sonido', 'alert.volume':'Volumen', 'alert.listen':'Escuchar', 'alert.sound.hint':'Suena desde OBS, y solo si el overlay está en la escena al aire.',
  'sound.none':'Sin sonido', 'sound.chime':'Campanita', 'sound.pop':'Pop', 'sound.arcade':'Arcade', 'goal.follow':'Seguidores', 'goal.sub':'Subs', 'goal.custom':'Otra', 'goal.name':'Nombre', 'goal.value':'Ahora', 'goal.target':'Meta',
  'goal.fresh':'Arrancar de cero en cada stream', 'goal.fresh.hint':'Así también cuentan las subs renovadas', 'latest.hint':'Lo que todavía no tiene a nadie no aparece. Los nombres quedan de un stream al otro.', 'viewers.each':'También cada plataforma',
  'links.add':'Agregar enlace', 'links.kind':'Tipo', 'links.what':'Qué dice', 'links.gone':'Quitar', 'links.text':'Solo texto', 'links.seconds':'Segundos para cada uno', 'links.rest':'Pausa entre vueltas (s)', 'links.rest.hint':'0: queda siempre en pantalla',
  'camera.shape':'Forma', 'camera.wide':'Ancha 16:9', 'camera.classic':'Clásica 4:3', 'camera.square':'Cuadrada', 'camera.tall':'Vertical 9:16', 'camera.round':'Redonda', 'camera.name':'Nombre', 'camera.hint':'Para la redonda, ponele a tu cámara una máscara circular en OBS.',
  'emotes.when':'Aparecen', 'emotes.all':'Con cada mensaje', 'emotes.combo':'Cuando tres personas mandan el mismo', 'emotes.size':'Tamaño', 'emotes.limit':'A la vez, como mucho',
  'act.alert':'Repetir la alerta', 'done.alert':'Es la próxima', 'tool.alerts.off':'Pausar alertas', 'tool.alerts.on':'Reanudar alertas', 'ban.alert':'Alerta: {name}', 'ban.alerts.paused':'Las alertas están en pausa', 'ban.alerts.more':'{n} en espera', 'ban.skip':'Saltar', 'ban.resume':'Reanudar', 'ban.empty':'Descartar las demás',
  'ev.others':'y {n} más te siguen', 'ev.others.1':'y 1 más te sigue',
  'ov.pick':'Overlay'
};
export const dictionaries = { en:EN, es:ES };
const KEY = 'kc-lang';
let lang = 'en';

// Stored choice, else Spanish when the browser lists it.
export function initialLanguage() {
  try {
    const stored = localStorage.getItem(KEY);
    if (dictionaries[stored]) return stored;
  } catch { /* Storage blocked: follow the browser. */ }
  return (navigator.languages || [navigator.language]).some(l => String(l).toLowerCase().startsWith('es')) ? 'es' : 'en';
}
export function setLanguage(next, remember) {
  lang = dictionaries[next] ? next : 'en';
  document.documentElement.lang = lang;
  if (remember) try { localStorage.setItem(KEY, lang); } catch { /* Not remembered. */ }
}
export const language = () => lang;
export function t(key, values = {}) {
  return (dictionaries[lang][key] ?? EN[key] ?? key).replace(/\{(\w+)\}/g, (m, k) => values[k] ?? m);
}
// The first Streamer.bot action answered in sentences instead of codes: show those as they are.
export const why = code => ('why.' + code) in EN ? t('why.' + code) : String(code);
export function translate(root = document) {
  for (const el of root.querySelectorAll('[data-t]')) el.textContent = t(el.dataset.t);
  for (const el of root.querySelectorAll('[data-t-attr]')) {
    for (const pair of el.dataset.tAttr.split(',')) {
      const [name, key] = pair.split(':');
      el.setAttribute(name, t(key));
    }
  }
}
