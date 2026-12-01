# Privacy Policy

**Last updated: 1 December 2026**

## 1. Who we are

YuyuFrame is a Minecraft launcher developed by Ghasty. The source code of the launcher is public: https://github.com/GastlySneeze38/YuyuFrame. This policy describes what the launcher and the YuyuFrame servers do with your data. You are asked to accept it when you create a YuyuFrame account.

A YuyuFrame account is optional: the launcher installs and starts Minecraft without one. An account is needed for the membership, cloud sync, support tickets, crash reports, reviews, friends, and making the skin of an offline Minecraft account visible to other players.

## 2. Data we collect

**Account data.** When you create a YuyuFrame account we collect a **username**, an **e-mail address** and a **password**. The e-mail address is required and must be confirmed with a code we send to it. The password is stored only as an Argon2id hash, never in plain text. We do not ask for your real name, date of birth or postal address. We also record the date on which you accepted this policy, and the language of your launcher, so that our e-mails are written in it.

**Password check.** When you choose a password, we check that it does not appear in known data breaches, using the Have I Been Pwned service. Only the first five characters of a SHA-1 hash of the password are sent; neither the password nor its full hash ever leaves our server.

**Two-step sign-in.** Signing in requires a second step: a code sent to your e-mail address, or a code from an authenticator app if you set one up. The authenticator secret is stored encrypted, and your backup codes are stored as hashes. Our support staff cannot read either.

**Devices and sessions.** For each device you sign in from, we store the computer name, the operating system, the launcher version, an installation identifier created by the launcher, the IP address and the dates of first and last use. You can see these devices and sign them out from the account screen of the launcher.

**Device fingerprint.** The launcher sends a fingerprint of your computer: a salted SHA-256 hash of an identifier provided by the operating system. The raw identifier never leaves your computer. The fingerprint has one purpose: making a ban apply to the person rather than to one account. If an account is banned, its fingerprints and its e-mail address are kept on a block list for as long as the ban lasts.

**Security e-mails.** We e-mail you when something important happens on your account: sign-in from a new device, password changed or reset, e-mail address changed, authenticator app enabled, backup codes regenerated.

**Minecraft and Microsoft accounts.** When you sign in with Microsoft to play, the access and refresh tokens are exchanged directly between your computer and Microsoft, and stay **on your computer only**. They are never sent to YuyuFrame servers. If you are signed in to YuyuFrame, the launcher sends us the Minecraft username and UUID of the accounts you added, so that support can find your account from your Minecraft name.

**Skins of offline Minecraft accounts.** An offline Minecraft account has no skin at Mojang, so other players cannot see the one you chose. If you are signed in to YuyuFrame when you apply a skin to such an account, the launcher sends the skin image to our server, which passes it to MineSkin. MineSkin puts it on one of its own Minecraft accounts so that Mojang hosts it, and returns its address. The image is sent as unlisted, so it is not shown in MineSkin's public gallery; anyone who has its address at Mojang can still fetch it. Our server keeps neither the image nor the address. In game, the built-in client can then send the command `/skin url` with that address to a server you join, so that the server shows your skin to other players; you can turn this off in the "Player" module. Nothing is sent for a Microsoft account, or when you are not signed in to YuyuFrame.

**Friends and online status.** If you add friends, we store your friend list, the friend requests you send and receive, the players you block, and your friend settings. A friend request is sent with a **friend code**: your YuyuFrame username followed by four random digits, which you choose to give out (your username alone is not enough to add you). Your friend profile — the Minecraft account that represents you, a banner, a colour, a short bio, and a showcase of your rank and title — is shown to your friends by default; you choose, part by part, to show it to everyone or to nobody. If you report a player (username, bio, status), we store the report, what that player was showing at that moment, and your account, so our team can review it; the reported player is not told who reported them. Our team can hide a bio or delete a custom status that breaks the rules, with or without a report; the reports about that text are then closed. If you ask for a copy of your data, it includes your friends, requests, blocks, friend settings, profile, the reports you made and those about you (without who made them), and your competitive history. While you are signed in, the launcher tells our server every 30 seconds that it is open and what you are doing: in the launcher or in game, and in game the Minecraft version, the mod loader, whether you are in a duel (ranked or not, and its mode) and the address of the server you are playing on; outside a game, whether nobody has used your computer's keyboard or mouse for 10 minutes, so your friends see you as away (only that yes or no is sent, never what you type or click). Private and local addresses are never sent. This activity is kept **in memory only** and forgotten when you go offline. Your friends see your status (online, away, do not disturb, or offline if you choose to be invisible), the custom status text you write, and your activity unless you hide it. The server address is shown to **nobody by default**: you can show it to all your friends or to friends you pick. We also store the last time you were seen online, which your friends see while you are offline; it is not updated while you are invisible. Declining a request or blocking a player is never told to the other person.

**Discord (optional).** If you link your Discord account, Discord gives us your Discord user ID, username and display name, which we store with your account. The sign-in token Discord gives us is used once to read them, then revoked. Your friends see that you linked a Discord account, and your Discord username only if you choose to show it. If you allow it (on by default once linked), our Discord bot sends you your friends' game invites as direct messages: the friend's username, the server address and the Minecraft version. You can unlink at any time; nothing is kept. The status the launcher shows on your Discord profile is sent by the launcher to the Discord app on your computer, not through our servers. It shows the server you play on only if your friend settings show it to your friends, and its "Join" link then carries a signed reference to your YuyuFrame account, so whoever joins through it can send you a friend request.

**Competitive ranking.** When you play a ranked duel with a verified Microsoft account while signed in, the game sends the duel's record to our server, which recomputes the result to check it. The record is anonymised first (players become pseudonyms, the server address becomes a fingerprint). When the duel counts, we keep this anonymised record, so that ranks can be recomputed if the way duels are scored changes; a duel that does not count is read and then discarded. We keep your ranking state, a check log of each duel received, and a **duel history**: date, mode, result, score, length, ping, points won or lost, rank before and after, and — sent by the game and checked against the anonymised record — your opponent's Minecraft username and UUID and the address of the server. Your history and statistics are shown to you, and to your friends if you show them your competitive pages (the default). The global leaderboard shows the Minecraft username, rank and win rate of the 15 best players, unless they turn off "Show my rank" in game; the friends leaderboard shows yours to your friends if you show them your competitive pages. Missions are counted from this same duel history: we keep which missions you completed, when, and the XP they gave, and the profile banners and colours the season pass unlocked for you. At the start of each season, your rank goes down by one tier.

**Shared duels (on by default, can be turned off).** To improve how duels are scored, the game sends the 1v1 duels you play while signed in to our server, ranked or not, unless you turn off "Share my duels" in its PvP settings. The record is anonymised on your computer before it is sent: you and your opponent become pseudonyms that only your installation can link back to a player, and the server address becomes a fingerprint. It describes the fight itself — positions, movements, where players look, your health, hits, items used, the keys you hold, the contents of your hotbar and inventory — never your opponent's health or chat messages. It comes with a summary (mode, result, length, score) and the Minecraft and client versions, and is attached to your account so we can follow how a player's level changes from one duel to the next. Only our team sees shared duels; they are never shown to other players.

**Membership, services and payment.** YuyuFrame is run by a non-profit association. The membership fee and the cloud services added to it are paid through Stripe or Lemon Squeezy. You enter your payment details on their hosted page; YuyuFrame servers never receive your card number. We receive a signed notification saying what was paid (membership alone or with services, once or monthly), for which account, and the amount, and we keep it in a billing journal.

**Donations.** A donation is not tied to any account: the launcher and the website only open a donation link, and nothing that identifies you is sent with it. The payment provider receives your payment details directly; we receive its signed notification with the amount, which we keep in the billing journal without linking it to a YuyuFrame account.

**Cloud sync (a service added to the membership).** While automatic sync is on (Sync screen, on by default for members who added the service), the configuration of each of your instances is uploaded to our servers so it can be used on your other devices: the game and mod settings (`options.txt`, the `config` folder, shader settings, the settings of the built-in client) and your list of saved servers (names and addresses, without their icons). Mods, resource packs and shaders are never uploaded: only their name, size and fingerprint, and where to download them again (Modrinth, CurseForge or the Horizon registry). Worlds are never uploaded. Instances are synced on their own when the launcher starts and before and after each game; turning automatic sync off stops it. We also record which of your signed-in devices syncs which instance, only to show it on the Sync screen; this link disappears when you sign that device out or delete the instance. The same feature syncs your launcher settings (appearance, memory, behaviour — never your language or storage folder), your offline Minecraft accounts (name and identifier) with the web address of their skin when that skin is published, and the list of skins you wore that have a web address. Skin images themselves are never uploaded. We do not inspect this data beyond what is needed to run the feature.

**Usage statistics.** The launcher sends anonymous usage events (for example: launcher started, instance created, content installed, game launched) to PostHog, hosted in the European Union. They carry the installation identifier, the launcher version and the operating system, not your username or your e-mail address. You can turn them off at any time in the launcher settings.

**Crash reports.** Nothing is sent automatically. When Minecraft crashes, the launcher builds a report on your computer and shows it to you; it is sent only if you click the button. A report contains the error and the end of the game log, the list of installed mods, the Minecraft, mod loader and Java versions, the memory settings and Java flags, and a description of your machine (operating system, processor, graphics card, amount of memory). Sign-in tokens, e-mail addresses and paths containing your user folder are masked before the report is stored. The report is attached to your account so you can follow its status.

**Support tickets.** A ticket contains what you write and, if you choose to attach it, a diagnostic of your installation. Our team answers from a private channel on Discord: your messages are copied there, visible to the team only.

**Reviews.** If you leave a review from the launcher, your rating, your text and your username are published on the YuyuFrame website. You can edit or delete your review at any time.

**Language detection.** At the very first start, the launcher makes one request to Cloudflare to guess your country and pick a language. The result is not stored and not sent to us.

**What stays on your computer.** Your instances, worlds and settings, your Microsoft tokens, and the links you create to share an instance, options or a skin. Share links contain the data themselves and do not go through our servers.

## 3. How we use your data

Your data is used to sign you in and protect your account, to run the features you use (membership, cloud sync, support, crash reports, reviews), to enforce bans, and to understand how the launcher is used so we can improve it. We do not use your data for advertising and we do not sell it.

## 4. Where your data is stored and how it is protected

Account data, and cloud sync data if you use it, are stored on a server operated by the YuyuFrame developer. Connections use HTTPS. Passwords are hashed with Argon2id and a unique salt.

The databases are backed up every night. Backups are **encrypted before they leave our server** and stored with Backblaze B2; Backblaze cannot read them. They are kept for a limited period (35 days at most) and cannot be altered or deleted during that period. The contents of cloud sync are not included in these backups.

Access by our team goes through a private administration panel that is not reachable from the Internet, requires two-step sign-in, and records every action in an audit log.

## 5. Your rights (GDPR)

You have the right to:

- **Access** the data we hold about you, and receive a copy of it
- **Correct** inaccurate data (you can change your e-mail address and password from the launcher)
- **Delete** your account and the data attached to it
- **Object** to a processing of your data, or ask us to restrict it

To exercise these rights, open a support ticket from the launcher (Support screen) or contact us on the YuyuFrame Discord server. Please do not post personal data in a public GitHub issue. You also have the right to lodge a complaint with your data protection authority.

## 6. Data retention

- **Account data**: as long as your account exists. An account whose e-mail address is never confirmed is deleted 24 hours after it was created.
- **Cloud sync data**: until you delete the synced instance or your account.
- **Sessions and devices**: until you sign the device out; a device unused for 60 days no longer appears in your list.
- **Crash reports and support tickets**: until you delete them or your account. When an account is deleted, its crash reports are detached from it: the technical cause is kept, without any link to you.
- **Friends**: friend list, blocks, settings, profile and last time seen, until you change them or delete your account. Reports are kept until your account or the reported account is deleted. A declined friend request is deleted after 30 days, an unanswered one after 90 days. What you are doing in the launcher or in game is not stored.
- **Linked Discord account**: until you unlink it or delete your account. Game invites are not stored: they expire after 10 minutes.
- **Competitive ranking**: ranking state, duel history, the anonymised records of the duels that counted and completed missions as long as your account exists; the check log of each duel received, 180 days.
- **Shared duels**: as long as your account exists. Our team deletes those recorded by a game version that no longer serves, and you can ask for yours to be deleted through a support ticket. Turning off "Share my duels" stops new duels from being sent.
- **Billing journal**: kept after account deletion, because accounting rules require it.
- **Ban block list**: for as long as the ban lasts.
- **Backups**: a deleted account can remain in encrypted backups until they expire, 35 days at most.

## 7. Third parties

We rely on the following providers, each strictly for the feature it supports:

- **Stripe** and **Lemon Squeezy**: payment (they receive your billing details directly)
- **Microsoft** and **Mojang**: Minecraft sign-in and skins, directly from your computer
- **Modrinth** and **CurseForge**: search and download of mods, modpacks, resource packs and shaders
- **Ely.by**: the skin catalogue
- **MineSkin**: hosting the skin of an offline Minecraft account at Mojang (it receives the skin image from our server)
- **PostHog** (European Union): anonymous usage statistics, which you can turn off
- **Backblaze B2**: storage of encrypted backups
- **Brevo** (France): sending confirmation codes and security e-mails to your address
- **Discord**: the private channel where our team answers support tickets; if you link your account, the sign-in that tells us your Discord ID and the direct messages of game invites
- **Cloudflare**: the one-time country lookup at first start
- **Have I Been Pwned**: the breached-password check described above

Downloading the game, Java and mod loaders also contacts the servers of their publishers (Mojang, Adoptium, Fabric, Forge, NeoForge, Quilt). Like any server you connect to, they see your IP address. These providers process data under their own privacy policies.

## 8. Changes to this policy

We may update this policy. The date at the top shows the latest version, and the current text is always available in the launcher (Legal page, linked from the home screen and from the account creation form) and in the public repository.
