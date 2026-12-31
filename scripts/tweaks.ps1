# PC tweaks for the Tweaks page. Most are settings for THIS Windows user only; those marked admin = $true change the
# whole PC, so Windows asks "allow this app to make changes?" (this script re-runs itself elevated for just those). All can be undone:
# before changing anything the old values are written to data\tweaks-undo.json, and -Undo puts them back.
#   -List            {"tweaks":[{id,group,name,gain,cost,detail,level,rec,admin,restart,on,by}]}   by: you = duskscape. changed it
#                    and holds its undo record, windows = as Windows ships it, other = set some other way
#   -Apply a,b / -Undo a,b    switches those on / back, then prints the list again (plus "did":[ids], "failed":[ids])
#   -Check           what "Check my PC" would switch on here: {"picks":[{id,why}],"note"}. Reads only.
#   -Undo all        puts back everything duskscape. changed and still holds a record for, exactly as it was
#   -Describe        the definitions as JSON, for scripts\test-tweaks.js. Reads and changes nothing.
#   -Apps            the preinstalled apps from $Bloat that are on this PC;  -Remove A,B uninstalls them for this user
#   -Hardware        reads the PC's parts and prints advice (BIOS, memory, overclocking). Reads only, changes nothing.
#   -Startup         the apps that open with Windows;  -StartupOn / -StartupOff ids  switch them (like Task Manager's Startup tab)
#   -SelfTest        proves apply and undo on a throwaway registry key
# To add a tweak: one line in $Tweaks. Nothing here takes a command from the page, only ids from these lists.
param([switch]$List, [switch]$Check, [switch]$Describe, [string]$Apply = '', [string]$Undo = '', [switch]$Apps, [string]$Remove = '', [switch]$Hardware, [switch]$SelfTest,
  [switch]$Startup, [string]$StartupOn = '', [string]$StartupOff = '',
  [string]$UndoFile = (Join-Path $PSScriptRoot '..\data\tweaks-undo.json'), [string]$Result = '', [int]$Build = [Environment]::OSVersion.Version.Build)   # -Result: the elevated copy writes its failures here; -Build: Windows' build number, given only by the test
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Out($o) { ConvertTo-Json -InputObject $o -Compress -Depth 6; exit }

# One registry value: where, name, the tweaked value, what "off" is when we have no record (nothing = delete it, the
# Windows default), and what Windows assumes when the value is missing (so "already on" shows correctly).
function Reg($p, $n, $v, $off = $null, $d = $null) { @{ p = $p; n = $n; v = $v; off = $off; d = $d } }
$CDM = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
$HIGH = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c'; $BALANCED = '381b4222-f694-41f0-9685-ff5bb260df2e'   # Windows' built-in power plans
$ADV = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; $DESK = 'HKCU:\Control Panel\Desktop'; $ACC = 'HKCU:\Control Panel\Accessibility'
$START = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Start'; $PUSH = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications'; $NOTE = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
$SRCH = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\SearchSettings'
# group = the goal it sits under on the page (shown in this order). Every word the page shows is plain English:
#   name   a short name anyone understands          gain   ONE line: what you get
#   cost   what it costs or risks, if anything      detail the technical side, shown only behind "Details"
# level: safe = this user only and easy to live with (rec = $true: costs nothing at all, so "Switch on the recommended"
#        switches it on; the rest are a matter of taste or give a little something up),
#        more = changes the whole PC or trades something away: collapsed under "More, for experienced users".
# restart: 'restart' or 'signout' when the change only shows after that. admin: Windows asks for permission first.
# fits = for one that is not rec: given this PC ($pc: laptop, gpu, gaming, gb), says in a few words why it is worth it here, or nothing.
#        "Check my PC" offers those too. Never on one that can lose work (fastshutdown) or that does nothing measurable (ultimate, throttle).
# stock = $true: Windows ships with it on. gone = why duskscape. stopped offering it: it can only be undone, never switched on.
# w11 = $true: Windows 10 does not have what it changes, so there it counts as gone.
# Nothing here may switch off a Windows protection (Defender, updates, UAC, SmartScreen, firewall, Memory Integrity):
# scripts\test-tweaks.js refuses the list if one does.
$Groups = 'Faster games', 'Quicker PC', 'Fewer ads', 'More privacy', 'Start and taskbar', 'Quieter notifications', 'Less clutter'
$GFX = 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers'; $MM = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile'
$ULTIMATE = 'e9a42b02-d5df-448d-aa00-03f14749eb61'   # Windows' hidden Ultimate Performance plan, copied into the list on first use
$Tweaks = @(
  # ---- Faster games ----
  @{ id = 'windowedgames'; w11 = $true; group = 'Faster games'; level = 'safe'; rec = $true; kind = 'dx'; name = 'Smoother games in a window'
     gain = 'Games that run in a window respond as quickly as fullscreen ones.'
     detail = 'Windows'' own "Optimizations for windowed games" (Settings > System > Display > Graphics).'
     reg = @((Reg 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences' 'DirectXUserGlobalSettings' 'SwapEffectUpgradeEnable=1;')) }
  @{ id = 'gamemode'; group = 'Faster games'; level = 'safe'; rec = $true; stock = $true; name = 'Game Mode'
     gain = 'Windows gives the game you are playing first call on the PC and holds back updates meanwhile.'
     reg = @((Reg 'HKCU:\Software\Microsoft\GameBar' 'AutoGameModeEnabled' 1 0 1)) }   # (off = 0: with the value gone, Windows has it on)
  @{ id = 'gamedvr'; fits = { param($pc) if ($pc.gaming) { 'You have a graphics card made for games.' } }; group = 'Faster games'; level = 'safe'; name = 'No background game recording'
     gain = 'Windows stops quietly recording your games, which gives back a few frames.'
     cost = 'Game Bar clips stop. Windows may ask for an "ms-gamingoverlay" app if a game or controller opens Game Bar.'
     reg = @((Reg 'HKCU:\System\GameConfigStore' 'GameDVR_Enabled' 0 $null 1), (Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' 'AppCaptureEnabled' 0)) }
  @{ id = 'gamebarpad'; group = 'Faster games'; level = 'safe'; name = 'Controller button leaves your game alone'
     gain = 'The Xbox button on a controller stops popping Game Bar up over your game.'
     reg = @((Reg 'HKCU:\Software\Microsoft\GameBar' 'UseNexusForGameBarEnabled' 0), (Reg 'HKCU:\Software\Microsoft\GameBar' 'ShowStartupPanel' 0)) }
  @{ id = 'stickykeys'; fits = { param($pc) if ($pc.gaming -and -not ([int]"0$(Cur @{ p = "$ACC\StickyKeys"; n = 'Flags' })" -band 1)) { 'You play games, and Sticky Keys is not in use.' } }; group = 'Faster games'; level = 'safe'; restart = 'signout'; name = 'No Sticky Keys pop-up mid-game'
     gain = 'Pressing Shift five times no longer throws a question over your game.'
     cost = 'Only the keyboard shortcuts go. The features stay in Settings > Accessibility.'
     reg = @((Reg "$ACC\StickyKeys" 'Flags' '506' '510' '510'), (Reg "$ACC\Keyboard Response" 'Flags' '122' '126' '126'), (Reg "$ACC\ToggleKeys" 'Flags' '58' '62' '62')) }
  @{ id = 'mouseaccel'; fits = { param($pc) if ($pc.gaming -and -not $pc.laptop) { 'You play games with a mouse.' } }; group = 'Faster games'; level = 'safe'; restart = 'signout'; name = 'Steady mouse aim'
     gain = 'The pointer moves the same distance however fast you move the mouse, which helps aiming.'
     cost = 'Feels strange for a day or so.'; detail = 'Mouse acceleration ("Enhance pointer precision") off.'
     reg = @((Reg 'HKCU:\Control Panel\Mouse' 'MouseSpeed' '0' '1' '1'), (Reg 'HKCU:\Control Panel\Mouse' 'MouseThreshold1' '0' '6' '6'), (Reg 'HKCU:\Control Panel\Mouse' 'MouseThreshold2' '0' '10' '10')) }
  # Windows 11's power mode (Settings > System > Power): on laptops it is what lets the processor and graphics card run
  # at full speed (Ultimate Performance is not offered on battery-powered PCs). Only acts on the Balanced plan.
  @{ id = 'powermode'; fits = { param($pc) if (-not $pc.laptop) { 'This PC has no battery to save.' } }; group = 'Faster games'; level = 'safe'; kind = 'powermode'; name = 'Best performance power mode'
     gain = 'Windows runs the processor and graphics card at full speed. Helps laptops most.'
     cost = 'More heat and fan noise, and a shorter battery life.'
     detail = 'Settings > System > Power > Power mode: Best performance. Shows as on when the PC already runs a full-speed power plan.' }
  @{ id = 'hags'; fits = { param($pc) if ($pc.gpu -match 'RTX [45]0\d\d') { "$($Matches[0]): its frame generation needs this." } }; group = 'Faster games'; level = 'more'; admin = $true; restart = 'restart'; name = 'Graphics card plans its own work'
     gain = 'Can make games respond a touch faster, and some frame-boosting features need it.'
     cost = 'On some PCs it causes stutter instead. Undo it if games feel worse.'
     detail = 'Hardware-accelerated GPU scheduling. DLSS Frame Generation needs it.'; reg = @((Reg $GFX 'HwSchMode' 2 $null)) }
  @{ id = 'ultimate'; group = 'Faster games'; level = 'more'; admin = $true; kind = 'ultimate'; name = 'Processor never slows down'
     gain = 'The processor stays at full speed, so there are no tiny waits while it speeds back up.'
     cost = 'More heat and power use, even when the PC is doing nothing. Not for laptops.'
     detail = 'Makes Windows'' hidden Ultimate Performance power plan the active one (powercfg). Undo goes back to the plan you had.' }
  @{ id = 'throttle'; group = 'Faster games'; level = 'more'; admin = $true; name = 'Background apps keep full speed'
     gain = 'Windows stops slowing down apps it thinks are in the background, such as Discord or OBS while you play.'
     cost = 'Uses a bit more power. May have no effect on recent Windows 11.'
     reg = @((Reg 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling' 'PowerThrottlingOff' 1)) }
  # ---- Quicker PC ----
  @{ id = 'startdelay'; group = 'Quicker PC'; level = 'safe'; rec = $true; name = 'Startup apps open straight away'
     gain = 'Your startup apps open as soon as you sign in, instead of after a ten-second wait.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize' 'StartupDelayInMSec' 0)) }
  @{ id = 'menudelay'; fits = { param($pc) 'Costs nothing.' }; group = 'Quicker PC'; level = 'safe'; restart = 'signout'; name = 'Menus open instantly'
     gain = 'Removes the short pause before a menu opens.'; reg = @((Reg $DESK 'MenuShowDelay' '0' '400' '400')) }
  @{ id = 'hover'; group = 'Quicker PC'; level = 'safe'; restart = 'signout'; name = 'Faster hover pop-ups'
     gain = 'Tooltips show up almost at once.'; cost = 'Tooltips can pop up by accident.'; reg =@((Reg 'HKCU:\Control Panel\Mouse' 'MouseHoverTime' '100' '400' '400')) }
  @{ id = 'winanim'; fits = { param($pc) if ($pc.weak) { 'This PC is short of memory or graphics power.' } }; group = 'Quicker PC'; level = 'safe'; restart = 'signout'; name = 'Windows open without sliding'
     gain = 'Windows appear and minimise at once, which feels snappier.'; cost = 'Looks plainer.'
     reg = @((Reg "$DESK\WindowMetrics" 'MinAnimate' '0' '1' '1')) }
  @{ id = 'taskanim'; group = 'Quicker PC'; level = 'safe'; name = 'Taskbar without animations'
     gain = 'Buttons on the Windows taskbar stop sliding and fading.'; cost = 'Looks plainer.'
     reg = @((Reg $ADV 'TaskbarAnimations' 0 $null 1)) }
  @{ id = 'transparency'; fits = { param($pc) if ($pc.weak) { 'This PC is short of memory or graphics power.' } }; group = 'Quicker PC'; level = 'safe'; name = 'No see-through effects'
     gain = 'Windows stops blurring what is behind menus and the taskbar. Helps most on older PCs.'; cost = 'Looks plainer.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' 'EnableTransparency' 0 $null 1)) }
  @{ id = 'fastshutdown'; group = 'Quicker PC'; level = 'more'; restart = 'signout'; name = 'Quicker shut down'
     gain = 'The PC shuts down sooner, without waiting for slow apps.'
     cost = 'An app with unsaved work is closed without asking, so that work can be lost.'
     reg = @((Reg $DESK 'AutoEndTasks' '1'), (Reg $DESK 'HungAppTimeout' '2000'), (Reg $DESK 'WaitToKillAppTimeout' '5000')) }
  # ---- Fewer ads ----
  @{ id = 'tips'; group = 'Fewer ads'; level = 'safe'; rec = $true; name = 'No tips, suggestions or ads from Windows'
     gain = 'No more suggested apps installing themselves, and no ads in Settings or notifications.'
     reg = @('SilentInstalledAppsEnabled', 'SystemPaneSuggestionsEnabled', 'SoftLandingEnabled', 'SubscribedContent-310093Enabled', 'SubscribedContent-338388Enabled', 'SubscribedContent-338389Enabled',
             'SubscribedContent-338393Enabled', 'SubscribedContent-353694Enabled', 'SubscribedContent-353696Enabled' | ForEach-Object { Reg $CDM $_ 0 $null 1 }) }
  @{ id = 'locktips'; group = 'Fewer ads'; level = 'safe'; rec = $true; name = 'Clean lock screen'
     gain = 'The lock screen stops showing facts, tips and adverts over your picture.'
     reg = @((Reg $CDM 'RotatingLockScreenOverlayEnabled' 0 $null 1), (Reg $CDM 'SubscribedContent-338387Enabled' 0 $null 1)) }
  @{ id = 'finishsetup'; group = 'Fewer ads'; level = 'safe'; rec = $true; name = 'No "finish setting up" reminders'
     gain = 'Stops the full-screen reminder after updates that pushes Microsoft 365 and OneDrive.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement' 'ScoobeSystemSettingEnabled' 0 $null 1)) }
  @{ id = 'syncads'; group = 'Fewer ads'; level = 'safe'; rec = $true; name = 'No adverts in File Explorer'
     gain = 'File Explorer stops showing banners that sell OneDrive storage and Microsoft 365.'
     reg = @((Reg $ADV 'ShowSyncProviderNotifications' 0 $null 1)) }
  @{ id = 'startrecs'; w11 = $true; group = 'Fewer ads'; level = 'safe'; rec = $true; name = 'No recommendations in the Start menu'
     gain = 'Windows stops suggesting apps, tips and shortcuts in Start. The Recommended area may still show.'
     reg = @((Reg $ADV 'Start_IrisRecommendations' 0 $null 1)) }
  @{ id = 'highlights'; group = 'Fewer ads'; level = 'safe'; rec = $true; name = 'Plain search box'
     gain = 'Windows search stops showing news, games and "today in history" pictures.'
     reg = @((Reg $SRCH 'IsDynamicSearchBoxEnabled' 0 $null 1)) }
  @{ id = 'feedback'; group = 'Fewer ads'; level = 'safe'; rec = $true; name = 'No "rate Windows" pop-ups'
     gain = 'Windows stops asking you for feedback.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Siuf\Rules' 'NumberOfSIUFInPeriod' 0)) }
  @{ id = 'startaccount'; group = 'Fewer ads'; level = 'safe'; name = 'No account nags in the Start menu'
     gain = 'The Start menu stops asking you to back up, sign in or finish your Microsoft account.'
     reg = @((Reg $ADV 'Start_AccountNotifications' 0 $null 1)) }
  # ---- More privacy ----
  @{ id = 'adid'; group = 'More privacy'; level = 'safe'; rec = $true; name = 'No personal advertising ID'
     gain = 'Apps can no longer use an ID tied to you to aim ads at you.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo' 'Enabled' 0 $null 1)) }
  @{ id = 'tailored'; group = 'More privacy'; level = 'safe'; rec = $true; name = 'No ads based on how you use the PC'
     gain = 'Microsoft stops using your usage data to personalise tips and ads.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy' 'TailoredExperiencesWithDiagnosticDataEnabled' 0)) }
  @{ id = 'langlist'; group = 'More privacy'; level = 'safe'; rec = $true; name = 'Websites cannot see your languages'
     gain = 'Sites are no longer told which languages your PC has, one of the ways they recognise you.'
     reg = @((Reg 'HKCU:\Control Panel\International\User Profile' 'HttpAcceptLanguageOptOut' 1)) }
  @{ id = 'typingdata'; group = 'More privacy'; level = 'safe'; rec = $true; name = 'Typing is not sent to Microsoft'
     gain = 'Windows stops sending samples of what you type and write.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Input\TIPC' 'Enabled' 0)) }
  @{ id = 'inking'; group = 'More privacy'; level = 'safe'; name = 'No personal typing dictionary'
     gain = 'Windows stops building a dictionary from what you type and from your contacts.'; cost = 'Text suggestions get less personal.'
     reg = @((Reg 'HKCU:\Software\Microsoft\InputPersonalization' 'RestrictImplicitInkCollection' 1), (Reg 'HKCU:\Software\Microsoft\InputPersonalization' 'RestrictImplicitTextCollection' 1),
             (Reg 'HKCU:\Software\Microsoft\InputPersonalization\TrainedDataStore' 'HarvestContacts' 0), (Reg 'HKCU:\Software\Microsoft\Personalization\Settings' 'AcceptedPrivacyPolicy' 0)) }
  @{ id = 'speech'; group = 'More privacy'; level = 'safe'; name = 'Voice is not sent to Microsoft'
     gain = 'Your voice is no longer sent online to be turned into text.'; cost = 'Voice typing (Windows key + H) stops working.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy' 'HasAccepted' 0)) }
  @{ id = 'searchhistory'; group = 'More privacy'; level = 'safe'; name = 'Search does not remember'
     gain = 'Windows search stops keeping what you looked for, and stops searching your Microsoft account online.'
     reg = @((Reg $SRCH 'IsDeviceSearchHistoryEnabled' 0 $null 1), (Reg $SRCH 'IsMSACloudSearchEnabled' 0 $null 1), (Reg $SRCH 'IsAADCloudSearchEnabled' 0 $null 1)) }
  @{ id = 'trackapps'; group = 'More privacy'; level = 'safe'; name = 'Apps you open are not recorded'
     gain = 'Windows stops recording which apps you open, so it has nothing to suggest from.'; cost = 'The "Most used" list in the Start menu goes empty.'
     reg = @((Reg $ADV 'Start_TrackProgs' 0 $null 1)) }
  @{ id = 'recentdocs'; group = 'More privacy'; level = 'safe'; name = 'Recent files are not remembered'
     gain = 'Windows stops recording which files you open, so it has nothing to suggest from.'
     cost = 'Recent files disappear from the Start menu, File Explorer and taskbar right-clicks.'
     reg = @((Reg $ADV 'Start_TrackDocs' 0 $null 1)) }
  # ---- Start and taskbar ---- (signout: Windows' taskbar reads these when it starts)
  @{ id = 'taskview'; group = 'Start and taskbar'; level = 'safe'; name = 'No Task View button'
     gain = 'Takes that button off the Windows taskbar. Windows key + Tab still works.'
     reg = @((Reg $ADV 'ShowTaskViewButton' 0 $null 1)) }
  @{ id = 'searchbox'; group = 'Start and taskbar'; level = 'safe'; name = 'No search box on the taskbar'
     gain = 'Frees up room on the Windows taskbar. Press the Windows key and type to search, as before.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' 'SearchboxTaskbarMode' 0 $null 1)) }
  @{ id = 'endtask'; w11 = $true; group = 'Start and taskbar'; level = 'safe'; name = '"End task" on the taskbar'
     gain = 'Right-click a frozen app on the Windows taskbar to close it, without opening Task Manager.'
     reg = @((Reg "$ADV\TaskbarDeveloperSettings" 'TaskbarEndTask' 1)) }
  @{ id = 'startleft'; w11 = $true; group = 'Start and taskbar'; level = 'safe'; restart = 'signout'; name = 'Start button on the left'
     gain = 'The Start button and your apps sit at the left of the Windows taskbar, as in Windows 10.'
     reg = @((Reg $ADV 'TaskbarAl' 0 $null 1)) }
  @{ id = 'tasknames'; group = 'Start and taskbar'; level = 'safe'; restart = 'signout'; name = 'Names on taskbar buttons'
     gain = 'Every open window gets its own button with its name, instead of one icon per app.'; cost = 'The Windows taskbar fills up sooner.'
     reg = @((Reg $ADV 'TaskbarGlomLevel' 2 $null 0), (Reg $ADV 'MMTaskbarGlomLevel' 2 $null 0)) }
  @{ id = 'clocksecs'; group = 'Start and taskbar'; level = 'safe'; restart = 'signout'; name = 'Clock with seconds'
     gain = 'The clock on the Windows taskbar shows seconds too.'; cost = 'Uses a tiny bit more power, so skip it on a laptop.'
     reg = @((Reg $ADV 'ShowSecondsInSystemClock' 1 $null 0)) }
  @{ id = 'startnew'; w11 = $true; group = 'Start and taskbar'; level = 'safe'; name = 'No "recently added" in the Start menu'
     gain = 'The Start menu stops putting newly installed apps in front of you.'
     reg = @((Reg $START 'ShowRecentList' 0 $null 1)) }
  @{ id = 'startmost'; w11 = $true; group = 'Start and taskbar'; level = 'safe'; name = 'No "most used" in the Start menu'
     gain = 'The Start menu stops listing the apps you open most.'
     reg = @((Reg $START 'ShowFrequentList' 0 $null 1)) }
  @{ id = 'widgets'; w11 = $true; group = 'Start and taskbar'; level = 'more'; admin = $true; restart = 'signout'; name = 'No Widgets or news feed'
     gain = 'Takes Widgets, with its news feed, off the Windows taskbar.'; cost = 'Goes for everyone who uses this PC.'
     reg = @((Reg 'HKLM:\SOFTWARE\Policies\Microsoft\Dsh' 'AllowNewsAndInterests' 0 $null 1)) }
  # ---- Quieter notifications ----
  @{ id = 'toastsound'; group = 'Quieter notifications'; level = 'safe'; name = 'Notifications without a sound'
     gain = 'Notifications still show, but no longer make a noise.'
     reg = @((Reg $NOTE 'NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND' 0 $null 1)) }
  @{ id = 'toastlock'; group = 'Quieter notifications'; level = 'safe'; name = 'No notifications on the lock screen'
     gain = 'Nobody can read your messages while the PC is locked.'
     reg = @((Reg $NOTE 'NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK' 0 $null 1), (Reg $PUSH 'LockScreenToastEnabled' 0 $null 1)) }
  @{ id = 'taskflash'; w11 = $true; group = 'Quieter notifications'; level = 'safe'; name = 'No flashing taskbar buttons'
     gain = 'Apps can no longer flash on the Windows taskbar to get your attention.'
     reg = @((Reg $ADV 'TaskbarFlashing' 0 $null 1)) }
  @{ id = 'toastoff'; group = 'Quieter notifications'; level = 'safe'; restart = 'signout'; name = 'No notifications at all'
     gain = 'Apps can no longer pop up messages in the corner of the screen.'; cost = 'You also miss the ones you want, such as calls, reminders and new messages.'
     reg = @((Reg $PUSH 'ToastEnabled' 0 $null 1)) }
  # ---- Less clutter ----
  @{ id = 'snapbar'; w11 = $true; group = 'Less clutter'; level = 'safe'; name = 'No layout picker when dragging'
     gain = 'Dragging a window to the top no longer drops down the layout picker. The sides still snap.'
     reg = @((Reg $ADV 'EnableSnapBar' 0 $null 1)) }
  @{ id = 'fileext'; group = 'Less clutter'; level = 'safe'; name = 'Show file endings (.png, .exe)'
     gain = 'File names show their type, so a program pretending to be a picture is easy to spot.'
     reg = @((Reg $ADV 'HideFileExt' 0 $null 1)) }
  @{ id = 'thispc'; group = 'Less clutter'; level = 'safe'; name = 'File Explorer opens on your drives'
     gain = 'Opens on This PC, with your drives and folders, instead of a page of recent files.'
     reg = @((Reg $ADV 'LaunchTo' 1)) }
  @{ id = 'quickrecent'; group = 'Less clutter'; level = 'safe'; name = 'No recent files in File Explorer'
     gain = 'File Explorer stops filling its Home page with recently used files and folders.'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer' 'ShowRecent' 0 $null 1), (Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer' 'ShowFrequent' 0 $null 1)) }

  # ---- No longer offered (gone = why). Kept only so that someone who switched one on with an older duskscape. can still
  # undo it exactly: the page lists one only while it is on and duskscape. holds its undo record, and it can't be switched on. ----
  @{ id = 'hvci'; group = 'Faster games'; level = 'more'; admin = $true; restart = 'restart'; name = 'Memory Integrity switched off'
     gone = 'it switches off a Windows protection against harmful drivers'
     reg = @((Reg 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity' 'Enabled' 0 1 1)) }
  @{ id = 'vbs'; group = 'Faster games'; level = 'more'; admin = $true; restart = 'restart'; kind = 'vbs'; name = 'Windows'' protected layer switched off'
     gone = 'it switches off a Windows protection layer, and breaks some games'' anti-cheat'
     detail = 'Virtualization-based security, and the hypervisor''s start setting (bcdedit).'
     reg = @((Reg 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' 'EnableVirtualizationBasedSecurity' 0)) }
  @{ id = 'mmcss'; group = 'Faster games'; level = 'more'; admin = $true; name = 'Games get first pick of the processor'
     gone = 'tests show no gain: almost no current game uses the setting it changes'
     reg = @((Reg $MM 'SystemResponsiveness' 10 20 20), (Reg "$MM\Tasks\Games" 'Priority' 6 2 2), (Reg "$MM\Tasks\Games" 'Scheduling Category' 'High' 'Medium' 'Medium'), (Reg "$MM\Tasks\Games" 'SFIO Priority' 'High' 'Normal' 'Normal')) }
  @{ id = 'power'; group = 'Faster games'; level = 'more'; kind = 'power'; name = 'High performance power plan'
     gone = 'many Windows 11 PCs no longer have this plan, and "Best performance power mode" does the same job' }
  @{ id = 'bgapps'; group = 'Quicker PC'; level = 'more'; name = 'Background apps off'
     gone = 'Windows 11 ignores this setting'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' 'GlobalUserDisabled' 1 $null 0), (Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' 'BackgroundAppGlobalToggle' 0 $null 1)) }
  @{ id = 'dragfull'; group = 'Quicker PC'; level = 'more'; restart = 'signout'; name = 'Outline while dragging windows'
     gone = 'it makes no difference to speed on Windows 11'; reg = @((Reg $DESK 'DragFullWindows' '0' '1' '1')) }
  @{ id = 'iconfx'; group = 'Quicker PC'; level = 'more'; name = 'Plain icon labels and selection box'
     gone = 'it makes no difference to speed'; reg = @((Reg $ADV 'ListviewShadow' 0 $null 1), (Reg $ADV 'ListviewAlphaSelect' 0 $null 1)) }
  @{ id = 'peek'; group = 'Quicker PC'; level = 'more'; name = 'Desktop peek off'
     gone = 'Windows 11 no longer has the feature it switched off'; reg = @((Reg 'HKCU:\Software\Microsoft\Windows\DWM' 'EnableAeroPeek' 0 $null 1)) }
  @{ id = 'bing'; group = 'Fewer ads'; level = 'more'; name = 'Web results in Windows search off'
     gone = 'current versions of Windows 11 ignore this setting'
     reg = @((Reg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' 'BingSearchEnabled' 0 $null 1)) }
  @{ id = 'copilotbtn'; group = 'Less clutter'; level = 'more'; name = 'Copilot button off the taskbar'
     gone = 'current versions of Windows 11 no longer have that button'; reg = @((Reg $ADV 'ShowCopilotButton' 0 $null 1)) }
  @{ id = 'wallpaperq'; group = 'Less clutter'; level = 'more'; name = 'Full-quality desktop wallpaper'
     gone = 'the difference is too small to see'; reg = @((Reg $DESK 'JPEGImportQuality' 100)) }
)
if ($Build -lt 22000) {   # Windows 10: what it lacks can only be undone (a record can come from another PC or an older Windows), and three texts name its own places
  foreach ($t in $Tweaks) {
    if ($t.w11 -and -not $t.gone) { $t.gone = 'Windows 10 does not have what it changes'; $t.rec = $false; $t.level = 'more' }
    if ($t.id -eq 'stickykeys') { $t.cost = $t.cost.Replace('Accessibility', 'Ease of Access') }
    if ($t.id -eq 'powermode') { $t.detail = $t.detail.Replace('Settings > System > Power > Power mode', 'The power slider behind the battery icon') }
    if ($t.id -eq 'quickrecent') { $t.gain = $t.gain.Replace('Home page', 'Quick access page') }
  }
}
if (($Tweaks.id | Sort-Object -Unique).Count -ne $Tweaks.Count -or ($Tweaks | Where-Object { $Groups -notcontains $_.group })) { throw 'tweak list: a repeated id or an unknown group' }
# Preinstalled apps people often remove. Never ticked for you. Most can be had again from the Microsoft Store; those Microsoft
# has taken out of it say so in their name (learn.microsoft.com, "Deprecated features in the Windows client").
$Bloat = [ordered]@{ 'Microsoft.BingNews' = 'News'; 'Microsoft.BingWeather' = 'Weather'; 'Microsoft.BingSearch' = 'Bing search app'; 'Microsoft.Copilot' = 'Copilot'; 'Microsoft.GetHelp' = 'Get Help'
  'Microsoft.Getstarted' = 'Tips'; 'Microsoft.MicrosoftOfficeHub' = 'Microsoft 365 (Office hub)'; 'Microsoft.MicrosoftSolitaireCollection' = 'Solitaire'; 'Microsoft.People' = 'People'
  'Microsoft.PowerAutomateDesktop' = 'Power Automate'; 'Microsoft.Todos' = 'To Do'; 'Microsoft.WindowsFeedbackHub' = 'Feedback Hub'; 'Microsoft.WindowsMaps' = 'Maps (can''t be reinstalled)'; 'Microsoft.ZuneVideo' = 'Films & TV'
  'Microsoft.YourPhone' = 'Phone Link'; 'MicrosoftTeams' = 'Teams (personal)'; 'MSTeams' = 'Teams'; 'Microsoft.549981C3F5F10' = 'Cortana'
  'Clipchamp.Clipchamp' = 'Clipchamp'; 'Microsoft.OutlookForWindows' = 'Outlook (new)'; 'Microsoft.Windows.DevHome' = 'Dev Home'; 'Microsoft.MixedReality.Portal' = 'Mixed Reality Portal'
  'Microsoft.Microsoft3DViewer' = '3D Viewer (can''t be reinstalled)'; 'Microsoft.SkypeApp' = 'Skype'; '7EE7776C.LinkedInforWindows' = 'LinkedIn'; 'Microsoft.GamingApp' = 'Xbox app (Game Pass games need it)' }

function Cur($r) { $k = Get-ItemProperty -Path $r.p -Name $r.n -ErrorAction SilentlyContinue; if ($null -eq $k) { $null } else { $k.($r.n) } }
function SetVal($p, $n, $v) {
  if (-not (Test-Path $p)) { New-Item -Path $p -Force | Out-Null }
  if ($v -is [string]) { Set-ItemProperty -Path $p -Name $n -Value $v -Type String } else { Set-ItemProperty -Path $p -Name $n -Value ([int]$v) -Type DWord }
}
function ActivePlan { $m = [regex]::Match((powercfg /getactivescheme | Out-String), '[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}'); $m.Value }
# The Ultimate Performance plan on this PC: the copy duskscape. made (its id is in the undo record), else by its English name, which other languages translate.
function UltimatePlan { $l = powercfg /list | Out-String; $c = "$(@((LoadUndo)['ultimate'])[0].copy)"; if ($c -and $l -match $c) { return $c }; $m = [regex]::Match($l, '([0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12})\s+\(Ultimate Performance\)'); if ($m.Success) { $m.Groups[1].Value } else { '' } }
# Windows 11's power mode (an "overlay" on the Balanced plan), through the same calls the Settings app makes
$BESTPERF = [Guid]'ded574b5-45a0-4f42-8737-46345c09c238'
function PowApi { if (-not ('DuskscapePow.Api' -as [type])) { Add-Type -Namespace DuskscapePow -Name Api -MemberDefinition '[DllImport("powrprof.dll")] public static extern uint PowerGetActualOverlayScheme(out Guid g); [DllImport("powrprof.dll")] public static extern uint PowerSetActiveOverlayScheme(Guid g);' } }
function Overlay { PowApi; $g = [Guid]::Empty; [void][DuskscapePow.Api]::PowerGetActualOverlayScheme([ref]$g); $g }
function SetOverlay($g) { PowApi; if ([DuskscapePow.Api]::PowerSetActiveOverlayScheme([Guid]$g) -ne 0) { throw 'Windows would not change the power mode' } }
# virtualization-based security: running now? (0 off, 1 set up but not running, 2 running); the hypervisor's start setting
function VbsRunning { try { (Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard -ErrorAction Stop).VirtualizationBasedSecurityStatus -eq 2 } catch { $false } }
function HvLaunch { $m = [regex]::Match((bcdedit /enum '{current}' | Out-String), 'hypervisorlaunchtype\s+(\w+)'); if ($m.Success) { $m.Groups[1].Value } else { 'Auto' } }
$IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
function IsOn($t) {
  if ($t.kind -eq 'power') { return (ActivePlan) -eq $HIGH }
  if ($t.kind -eq 'ultimate') { $u = UltimatePlan; return [bool]$u -and (ActivePlan) -eq $u }
  if ($t.kind -eq 'dx') { return "$(Cur $t.reg[0])" -match 'SwapEffectUpgradeEnable=1' }
  if ($t.kind -eq 'powermode') { $p = ActivePlan; $u = UltimatePlan; return $p -eq $HIGH -or $p -eq $ULTIMATE -or ([bool]$u -and $p -eq $u) -or (Overlay) -eq $BESTPERF }   # (only a full-speed plan or the overlay: Power Saver is not on)
  # (not running: nothing to gain; switched off here and waiting for the restart: done. The setting alone says little:
  # with it at 0, Virtual Machine Platform, WSL or Hyper-V still start the hypervisor and keep it running.)
  if ($t.kind -eq 'vbs') { return -not (VbsRunning) -or (LoadUndo).ContainsKey($t.id) }
  if ($t.id -eq 'stickykeys') { return -not ($t.reg | Where-Object { $c = Cur $_; if ($null -eq $c) { $c = $_.d }; [int]$c -band 4 }) }   # (bit 4: the keyboard shortcut. The other bits differ from PC to PC)
  foreach ($r in $t.reg) { $c = Cur $r; if ($null -eq $c) { $c = $r.d }; if ("$c" -ne "$($r.v)") { return $false } }
  $true
}
# The page's list reads this file while a change may be saving it, so both sides try again for up to a second. A file that can't be read stops the run; only one that
# was read and is not JSON is broken: it is kept as .bad and we start empty, instead of every run failing.
function Again($do) { for ($i = 1; ; $i++) { try { return & $do } catch { if ($i -ge 20) { throw }; Start-Sleep -Milliseconds 50 } } }
function LoadUndo {
  $h = @{}
  $s = Again { if (Test-Path -LiteralPath $UndoFile) { "$(Get-Content -LiteralPath $UndoFile -Raw)" } elseif ((Test-Path -LiteralPath "$UndoFile.tmp", $UndoFile) -contains $true -and $i -lt 20) { throw 'being saved' } }   # (.tmp, or a file that is there after all: between the two halves of a swap)
  if ($null -eq $s) { return $h }
  try { $j = ConvertFrom-Json $s; if ($j -is [System.Management.Automation.PSCustomObject]) { foreach ($pr in $j.PSObject.Properties) { $h[$pr.Name] = @($pr.Value) } } }
  catch { $h = @{}; try { Move-Item -Force -LiteralPath $UndoFile "$UndoFile.bad" } catch {} }
  $h
}
function SaveUndo($h) {   # (written aside, then swapped in: a cut-off save can not leave half a file)
  New-Item -ItemType Directory -Force (Split-Path $UndoFile) | Out-Null; $s = ConvertTo-Json -InputObject $h -Depth 6
  Again { Set-Content -LiteralPath "$UndoFile.tmp" -Value $s -Encoding UTF8 }; Again { Move-Item -Force -LiteralPath "$UndoFile.tmp" $UndoFile }
}
function TurnOn($t, $undo) {
  if (IsOn $t) { return }                                   # already on (by you or Windows): leave it and keep no record, so Undo never "restores" our own value
  if ($t.kind -eq 'power') {
    $undo[$t.id] = @(@{ plan = (ActivePlan) }); SaveUndo $undo; powercfg /setactive $HIGH 2>$null | Out-Null
    if ((ActivePlan) -ne $HIGH) { $undo.Remove($t.id); throw 'this PC has no High performance plan' }
    return
  }
  if ($t.kind -eq 'ultimate') {
    $was = ActivePlan; $u = UltimatePlan; $copy = "$(@($undo[$t.id])[0].copy)"
    if (-not $u) { $u = $copy = [regex]::Match((powercfg -duplicatescheme $ULTIMATE | Out-String), '[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}').Value }
    if (-not $u) { throw 'Windows would not make the Ultimate Performance plan' }
    $undo[$t.id] = @(@{ plan = $was; copy = $copy }); SaveUndo $undo; powercfg /setactive $u | Out-Null; return
  }
  if ($t.kind -eq 'powermode') { $undo[$t.id] = @(@{ overlay = "$(Overlay)" }); SaveUndo $undo; SetOverlay $BESTPERF; return }
  $was = @(); foreach ($r in $t.reg) {
    $c = Cur $r; $w = @($undo[$t.id]) | Where-Object { $_.p -eq $r.p -and $_.n -eq $r.n } | Select-Object -First 1
    if ($w -and $null -ne $c -and "$c" -eq "$($r.v)") { $was += $w } else { $was += @{ p = $r.p; n = $r.n; had = ($null -ne $c); old = $c } }   # still duskscape.'s value from last time (Windows flipped only some of them back): keep what was there before it
  }
  if ($t.kind -eq 'vbs') { $was += @{ hv = (HvLaunch) } }    # (and how the hypervisor started, for Undo)
  $undo[$t.id] = $was; SaveUndo $undo                      # the record first (on disk), the change second: a failure half-way can still be undone
  if ($t.kind -eq 'vbs') { bcdedit /set '{current}' hypervisorlaunchtype off | Out-Null; if ($LASTEXITCODE -ne 0) { throw 'bcdedit would not switch the hypervisor off' } }
  foreach ($r in $t.reg) {
    $v = $r.v; if ($t.kind -eq 'dx') { $v = ("$(Cur $r)" -replace 'SwapEffectUpgradeEnable=\d;?', '') + 'SwapEffectUpgradeEnable=1;' }   # keep the other DirectX settings in that one value
    SetVal $r.p $r.n $v
  }
}
function TurnBack($t, $undo) {
  $was = @($undo[$t.id])
  if ($t.kind -eq 'power' -or $t.kind -eq 'ultimate') {
    foreach ($plan in @($was[0].plan, $BALANCED | Where-Object { $_ })) { powercfg /setactive $plan | Out-Null; if ((ActivePlan) -eq $plan) { break } }   # (the plan you had may be gone by now)
    if ((ActivePlan) -ne $plan) { throw 'Windows would not switch the power plan back' }
    if ($was[0].copy) { powercfg /delete $was[0].copy | Out-Null }                               # duskscape.'s own copy: without the record it would not be found again, and the next one would come on top
    $undo.Remove($t.id); return
  }
  if ($t.kind -eq 'powermode') { $g = [Guid]::Empty; if ($was.Count -and $was[0].overlay) { $g = [Guid]$was[0].overlay }; SetOverlay $g; $undo.Remove($t.id); return }
  if ($t.kind -eq 'dx') {   # only our part of that one value goes back: Auto HDR and the others in it may have been changed since
    $c = "$(Cur $t.reg[0])" -replace 'SwapEffectUpgradeEnable=\d;?', ''; if ("$($was[0].old)" -match 'SwapEffectUpgradeEnable=\d') { $c += $Matches[0] + ';' }
    if ($c) { SetVal $t.reg[0].p $t.reg[0].n $c } else { Remove-ItemProperty -Path $t.reg[0].p -Name $t.reg[0].n -ErrorAction SilentlyContinue }; $undo.Remove($t.id); return
  }
  foreach ($r in $t.reg) {
    $w = $was | Where-Object { $_.p -eq $r.p -and $_.n -eq $r.n } | Select-Object -First 1
    if ($w -and $w.had) { SetVal $r.p $r.n $w.old }                                              # what you had before
    elseif ($w -or $null -eq $r.off) { Remove-ItemProperty -Path $r.p -Name $r.n -ErrorAction SilentlyContinue }   # there was nothing: back to nothing (Windows' default)
    else { SetVal $r.p $r.n $r.off }                                                             # switched on outside duskscape.: Windows' usual value
  }
  if ($t.kind -eq 'vbs') {   # (last, so a refusal still leaves the values above put back, and the record kept)
    $hv = ($was | Where-Object { $_.hv } | Select-Object -First 1).hv; if (-not $hv) { $hv = 'Auto' }
    bcdedit /set '{current}' hypervisorlaunchtype $hv | Out-Null; if ($LASTEXITCODE -ne 0) { throw 'bcdedit would not switch the hypervisor back' }
  }
  $undo.Remove($t.id)
}
# the technical side of a tweak, for the page's "Details": its own note, then each registry key and what is written there
function Detail($t) {
  $l = @(); if ($t.detail) { $l += $t.detail }
  $keys = [ordered]@{}; foreach ($r in $t.reg) { $k = $r.p -replace ':', ''; if (-not $keys.Contains($k)) { $keys[$k] = @() }; $keys[$k] += "$($r.n) = $($r.v)" }
  foreach ($k in $keys.Keys) { $l += "$k : $($keys[$k] -join ', ')" }
  $l -join "`n"
}
# what the page draws. A tweak duskscape. no longer offers (gone) is listed only while it is on and can be undone exactly.
function Listing($failed, $did) {
  $rec = LoadUndo
  $rows = foreach ($t in $Tweaks) {
    $mine = $rec.ContainsKey($t.id); if ($t.gone -and -not $mine) { continue }
    $on = [bool](IsOn $t); if ($t.gone -and -not $on) { continue }
    $who = if ($on -and $mine) { 'you' } elseif ($on -eq [bool]$t.stock) { 'windows' } else { 'other' }
    $gain = if ($t.gone) { "duskscape. no longer offers this: $($t.gone). Undo puts Windows back as it was." } else { $t.gain }
    @{ id = $t.id; group = $t.group; name = $t.name; gain = $gain; cost = "$($t.cost)"; detail = (Detail $t); level = $(if ($t.gone) { 'more' } else { $t.level }); rec = [bool]$t.rec
       gone = [bool]$t.gone; admin = [bool]$t.admin; restart = "$($t.restart)"; on = $on; by = $who; back = ($mine -and -not $on) }   # back: duskscape. switched it on, and something has set it back since
  }
  @{ failed = @($failed | Where-Object { $_ }); did = @($did | Where-Object { $_ }); tweaks = @($rows) }   # (Where: an empty list arrives as nothing, and @(nothing) would be one empty entry)
}
# "Check my PC": what is off and worth having on this PC, and why
function Picks($pc) {
  foreach ($t in $Tweaks) {
    if ($t.gone -or (-not $t.rec -and -not $t.fits) -or (IsOn $t)) { continue }
    $why = if ($t.rec) { 'Costs nothing.' } else { & $t.fits $pc }
    if ($why) { @{ id = $t.id; why = "$why" } }
  }
}
# the ids duskscape. changed, still on, with a record to put them back from ("Undo everything")
function Mine { $rec = LoadUndo; @($Tweaks | Where-Object { $rec.ContainsKey($_.id) -and (IsOn $_) } | ForEach-Object { $_.id }) }
function Done($ids, $failed) { @($ids | Where-Object { $_ -and $failed -notcontains $_ -and $Tweaks.id -contains $_ }) }
# after an undo, one that still shows as on was not undone (the power mode, while a full-speed plan is active). Not 'vbs': it reads as on until the restart.
function Undone($ids, $failed) { @(Done $ids $failed | Where-Object { $id = $_; $t = $Tweaks | Where-Object { $_.id -eq $id }; $t.kind -eq 'vbs' -or -not (IsOn $t) }) }

# Switches a list of ids on or back, saving the undo record. Returns the ids that failed.
# ($rec, not $undo: PowerShell ignores capitals, so "$undo" would be the -Undo text parameter and wreck the record.)
# Tweaks marked admin are handed to an elevated copy of this script (Windows asks first); the rest are done here.
function Change($ids, $on) {
  $rec = LoadUndo; $failed = @(); $elevate = @()
  foreach ($id in $ids) {
    $t = $Tweaks | Where-Object { $_.id -eq $id } | Select-Object -First 1; if (-not $t) { continue }
    if ($on -and $t.gone) { $failed += $id; continue }     # no longer offered: undo only
    if ($t.admin -and -not $IsAdmin) { $elevate += $id; continue }
    try { if ($on) { TurnOn $t $rec } else { TurnBack $t $rec } } catch { $failed += $id }
  }
  SaveUndo $rec                                            # saved before the elevated copy loads and saves the same file
  if ($elevate.Count) { $failed += Elevated @($(if ($on) { '-Apply' } else { '-Undo' }), ($elevate -join ',')) $elevate }
  , $failed
}
# Runs this script again as administrator with args; returns the ids that failed (all of them if you said No).
function Elevated($argList, $ids) {
  $out = Join-Path $env:TEMP "duskscape-tweaks-$PID.json"; Remove-Item $out -ErrorAction SilentlyContinue
  try { Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-UndoFile', "`"$UndoFile`"", '-Result', "`"$out`"") + $argList) }
  catch { return $ids }
  if (-not (Test-Path $out)) { return $ids }
  $f = @(Get-Content $out -Raw | ConvertFrom-Json); Remove-Item $out -ErrorAction SilentlyContinue; @($f | Where-Object { $_ })
}

# ---- startup apps: the same switches as Task Manager's Startup tab. Each entry's on/off lives in StartupApproved
# (first byte 2 = on, 3 = off; no value = on). Entries for all users ("whole PC") need admin to change. ----
$SA = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved'
function StartupList {
  $list = @()
  $places = @(
    @{ hive = 'HKCU:'; kind = 'Run'; key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' },
    @{ hive = 'HKLM:'; kind = 'Run'; key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run' },
    @{ hive = 'HKLM:'; kind = 'Run32'; key = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run' },
    @{ hive = 'HKCU:'; kind = 'StartupFolder'; dir = [Environment]::GetFolderPath('Startup') },
    @{ hive = 'HKLM:'; kind = 'StartupFolder'; dir = [Environment]::GetFolderPath('CommonStartup') })
  foreach ($pl in $places) {
    $names = @()
    if ($pl.key) { $k = Get-Item $pl.key -ErrorAction SilentlyContinue; if ($k) { $names = @($k.Property) } }
    else { $names = @(Get-ChildItem $pl.dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -ne 'desktop.ini' } | ForEach-Object { $_.Name }) }
    $approved = Get-Item "$($pl.hive)\$SA\$($pl.kind)" -ErrorAction SilentlyContinue
    foreach ($n in $names) {
      if (-not $n -or $n -eq 'SecurityHealth' -or $n -eq 'duskscape..lnk') { continue }   # the Windows Security icon stays; duskscape. has its own switch in Settings
      $b = if ($approved) { $approved.GetValue($n) } else { $null }
      $sha = [Security.Cryptography.SHA1]::Create()
      $id = -join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes("$($pl.hive)|$($pl.kind)|$n")) | Select-Object -First 6 | ForEach-Object { $_.ToString('x2') })
      $show = $n -replace '\.lnk$', ''
      if ($pl.key) { $m = [regex]::Match("$((Get-Item $pl.key).GetValue($n))", '^"?([^"]+?\.exe)', 'IgnoreCase')        # the program's own name, not the code it registered under
        if ($m.Success -and $m.Groups[1].Value -notmatch '[\\/]Update[.]exe$') { try {   # Update.exe = an app's updater (Discord's), whose own name says nothing
           $d = (Get-Item $m.Groups[1].Value -ErrorAction Stop).VersionInfo.FileDescription; if ($d -and $d.Trim()) { $show = $d.Trim() } } catch {} } }
      $list += @{ id = $id; name = $show; hive = $pl.hive; kind = $pl.kind; value = $n; admin = ($pl.hive -eq 'HKLM:'); on = -not ($b -and $b[0] % 2 -eq 1) }
    }
  }
  $list
}
function StartupSet($ids, $on) {
  $failed = @(); $elevate = @()
  foreach ($e in StartupList) {
    if ($ids -notcontains $e.id) { continue }
    if ($e.admin -and -not $IsAdmin) { $elevate += $e.id; continue }
    try {
      $p = "$($e.hive)\$SA\$($e.kind)"; if (-not (Test-Path $p)) { New-Item -Path $p -Force | Out-Null }
      Set-ItemProperty -Path $p -Name $e.value -Type Binary -Value ([byte[]](@($(if ($on) { 2 } else { 3 })) + @(0) * 11))
    } catch { $failed += $e.id }
  }
  if ($elevate.Count) { $failed += Elevated @($(if ($on) { '-StartupOn' } else { '-StartupOff' }), ($elevate -join ',')) $elevate }
  , $failed
}
function StartupOut($failed) { @{ failed = @($failed); apps = @(StartupList | Sort-Object { $_.name } | ForEach-Object { @{ id = $_.id; name = $_.name; admin = $_.admin; on = $_.on } }) } }

if ($SelfTest) {
  $key = 'HKCU:\Software\duskscape-selftest'; $dir = Join-Path $env:TEMP 'duskscape-tweaks-selftest [1]'; $UndoFile = "$dir\undo.json"   # (brackets: a folder name PowerShell reads as a pattern)
  function Clean { Remove-Item -LiteralPath $dir, $key -Recurse -Force -ErrorAction SilentlyContinue }; Clean
  # pretend power plans, power mode and hypervisor, in place of the real programs, before anything runs: nothing below can reach the PC's own settings
  $pc = @{ plan = 'aaaaaaaa-0000-0000-0000-000000000001'; made = 0; mode = [Guid]::Empty; hv = 'Off'; refuse = $false }; $pc.plans = @($pc.plan, $BALANCED, $HIGH)
  function powercfg {
    if ($args[0] -eq '/getactivescheme') { "GUID: $($pc.plan)  (x)" } elseif ($args[0] -eq '/list') { $pc.plans | ForEach-Object { "GUID: $_  (Ultimative Leistung)" } }
    elseif ($args[0] -eq '-duplicatescheme') { $pc.made++; $g = "bbbbbbbb-0000-0000-0000-00000000000$($pc.made)"; $pc.plans += $g; "GUID: $g  (Ultimative Leistung)" }
    elseif ($args[0] -eq '/setactive') { if ($pc.plans -contains $args[1] -and -not $pc.refuse) { $pc.plan = $args[1] } } elseif ($args[0] -eq '/delete') { $gone = $args[1]; $pc.plans = @($pc.plans | Where-Object { $_ -ne $gone }) } else { throw "powercfg $args" }
  }
  function bcdedit { if ($pc.refuse) { $global:LASTEXITCODE = 1 } else { $global:LASTEXITCODE = 0; if ($args[0] -eq '/set') { $pc.hv = $args[3] } } }
  function Overlay { $pc.mode }; function SetOverlay($g) { $pc.mode = [Guid]$g }; function VbsRunning { $false }
  $t = @{ id = 'test'; reg = @((Reg $key 'Fresh' 0), (Reg $key 'Had' '0' '400')) }
  New-Item $key -Force | Out-Null; SetVal $key 'Had' '123'
  $Tweaks = @($t)                                          # run the same code the page uses, on the throwaway tweak
  if ((Change @('test', 'nonsense') $true).Count) { throw 'apply reported a failure' }
  if (-not (IsOn $t)) { throw 'apply did not set the values' }
  $u = LoadUndo; if (-not $u.ContainsKey('test') -or @($u['test']).Count -ne 2) { throw 'no undo record on disk' }
  if ((Change @('test') $false).Count) { throw 'undo reported a failure' }
  if ((LoadUndo).ContainsKey('test')) { throw 'undo record not cleared' }
  if ((Cur $t.reg[0]) -ne $null) { throw 'undo left a value that was not there before' }
  if ((Cur $t.reg[1]) -ne '123') { throw 'undo did not restore the old value' }
  SetVal $key 'Fresh' 0; SetVal $key 'Had' '0'; TurnBack $t @{}            # switched on by someone else: no record
  if ((Cur $t.reg[0]) -ne $null -or (Cur $t.reg[1]) -ne '400') { throw 'undo without a record did not use the defaults' }
  $d = @{ id = 'dx'; kind = 'dx'; reg = @((Reg $key 'DX' 'SwapEffectUpgradeEnable=1;')) }; SetVal $key 'DX' 'VRROptimizeEnable=0;SwapEffectUpgradeEnable=0;'
  $Tweaks = @($d); if (IsOn $d) { throw 'dx: off read as on' }
  [void](Change @('dx') $true); if ((Cur $d.reg[0]) -ne 'VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;') { throw "dx: merge lost a setting: $(Cur $d.reg[0])" }
  [void](Change @('dx') $false); if ((Cur $d.reg[0]) -ne 'VRROptimizeEnable=0;SwapEffectUpgradeEnable=0;') { throw 'dx: undo did not restore' }
  [void](Change @('dx') $true); SetVal $key 'DX' 'VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;AutoHDREnable=1;'; [void](Change @('dx') $false)
  if ((Cur $d.reg[0]) -ne 'VRROptimizeEnable=0;AutoHDREnable=1;SwapEffectUpgradeEnable=0;' -or (LoadUndo).ContainsKey('dx')) { throw "dx: undo touched another setting: $(Cur $d.reg[0])" }
  Remove-ItemProperty $key 'DX'; [void](Change @('dx') $true); [void](Change @('dx') $false); if ($null -ne (Cur $d.reg[0])) { throw 'dx: undo left a value that was not there before' }
  # Windows flips one of several values back, then on again: undo still knows how all of them were
  $m = @{ id = 'many'; reg = @('A', 'B', 'C' | ForEach-Object { Reg $key $_ 0 $null 1 }) }; $Tweaks = @($m); 'A', 'B', 'C' | ForEach-Object { SetVal $key $_ 1 }
  [void](Change @('many') $true); SetVal $key 'B' 1; if (-not (Listing @() @()).tweaks[0].back) { throw 'one that was set back is not reported' }; [void](Change @('many') $true); if ((Listing @() @()).tweaks[0].back) { throw 'one that is on is reported as set back' }; [void](Change @('many') $false)
  if (($m.reg | ForEach-Object { Cur $_ }) -join ',' -ne '1,1,1') { throw 'a second switch-on lost the old values' }
  # "Check my PC": only what is off and fits this PC
  $Tweaks = @(@{ id = 'r'; rec = $true; reg = @((Reg $key 'P1' 1)) }, @{ id = 'f'; fits = { param($pc) if ($pc.gaming) { 'why' } }; reg = @((Reg $key 'P2' 1)) }, @{ id = 'n'; reg = @((Reg $key 'P3' 1)) }, @{ id = 'on'; rec = $true; reg = @((Reg $key 'P4' 1)) }); SetVal $key 'P4' 1
  if (((Picks @{ gaming = $true }).id -join ',') -ne 'r,f' -or (@(Picks @{ gaming = $false }).id -join ',') -ne 'r') { throw 'the check picked the wrong tweaks' }
  # the power plans, on a PC that is not in English
  $mine = $pc.plan; $u = @{ id = 'ultimate'; kind = 'ultimate' }; $pm = @{ id = 'powermode'; kind = 'powermode' }; $Tweaks = @($u, $pm)
  [void](Change @('ultimate') $true); if (-not (IsOn $u) -or $pc.made -ne 1) { throw 'ultimate: on, but reads as off' }
  powercfg /setactive $BALANCED; [void](Change @('ultimate') $true); if ($pc.made -ne 1) { throw 'ultimate: copied twice' }
  if (@(Undone @('powermode') (Change @('powermode') $false)).Count) { throw 'powermode: still on under a full-speed plan, but counted as undone' }
  $pc.refuse = $true; if (-not (Change @('ultimate') $false).Count -or -not (LoadUndo).ContainsKey('ultimate')) { throw 'ultimate: a refused undo must fail and keep its record' }
  $pc.refuse = $false; if (@(Undone @('ultimate') (Change @('ultimate') $false)).Count -ne 1 -or $pc.plan -ne $BALANCED -or $pc.plans.Count -ne 3) { throw 'ultimate: undo did not go back, or left its copy' }
  $pc.plan = $mine; [void](Change @('ultimate') $true); $pc.plans = @($pc.plans | Where-Object { $_ -ne $mine })
  if ((Change @('ultimate') $false).Count -or $pc.plan -ne $BALANCED) { throw 'ultimate: the old plan is gone, so undo must use Balanced' }
  $v = @{ id = 'vbs'; kind = 'vbs'; reg = @((Reg $key 'V' 0)) }; $Tweaks = @($v); SetVal $key 'V' 0; SaveUndo @{ vbs = @(@{ p = $key; n = 'V'; had = $true; old = 1 }, @{ hv = 'Auto' }) }
  $pc.refuse = $true; if (-not (Change @('vbs') $false).Count -or -not (LoadUndo).ContainsKey('vbs')) { throw 'vbs: a refused undo must fail and keep its record' }
  $pc.refuse = $false; if (@(Undone @('vbs') (Change @('vbs') $false)).Count -ne 1 -or $pc.hv -ne 'Auto' -or (Cur $v.reg[0]) -ne 1) { throw 'vbs: undo did not put it back' }
  # an undo file that can't be read right now is not a broken one
  SaveUndo @{ keep = @(@{ plan = 'x' }) }; $lock = [IO.File]::Open($UndoFile, 'Open', 'Read', 'None'); $stopped = $false
  try { [void](LoadUndo) } catch { $stopped = $true } finally { $lock.Close() }
  if (-not $stopped -or (Test-Path -LiteralPath "$UndoFile.bad") -or -not (LoadUndo).ContainsKey('keep')) { throw 'a busy undo file was taken for a broken one' }
  Set-Content -LiteralPath $UndoFile '{ half'; if ((LoadUndo).Count -or -not (Test-Path -LiteralPath "$UndoFile.bad")) { throw 'a broken undo file was not kept as .bad' }
  Clean
  Out @{ selftest = 'passed' }
}

# the elevated copy (see Elevated): do the work, write what failed, print nothing
if ($Result) {
  $f = if ($Apply) { Change $Apply.Split(',') $true } elseif ($Undo) { Change $Undo.Split(',') $false } elseif ($StartupOn) { StartupSet $StartupOn.Split(',') $true } else { StartupSet $StartupOff.Split(',') $false }
  ConvertTo-Json -InputObject @($f) | Set-Content -Path $Result -Encoding UTF8; exit
}
if ($Describe) {
  Out @{ groups = $Groups; tweaks = @(foreach ($t in $Tweaks) { @{ id = $t.id; group = $t.group; level = $t.level; rec = [bool]$t.rec; admin = [bool]$t.admin; restart = "$($t.restart)"; kind = "$($t.kind)"; gone = "$($t.gone)"
    fits = [bool]$t.fits; name = "$($t.name)"; gain = "$($t.gain)"; cost = "$($t.cost)"; detail = (Detail $t); reg = @(foreach ($r in $t.reg) { @{ p = $r.p; n = $r.n; v = $r.v; off = $r.off; d = $r.d } }) } }) }
}
if ($Apply) { $ids = $Apply.Split(','); $f = Change $ids $true; Out (Listing $f (Done $ids $f)) }
if ($Undo) { $ids = if ($Undo -eq 'all') { Mine } else { $Undo.Split(',') }; $f = Change $ids $false; Out (Listing $f (Undone $ids $f)) }
if ($Startup) { Out (StartupOut @()) }
if ($StartupOn) { Out (StartupOut (StartupSet $StartupOn.Split(',') $true)) }
if ($StartupOff) { Out (StartupOut (StartupSet $StartupOff.Split(',') $false)) }
if ($List) { Out (Listing @() @()) }
if ($Check) {
  $gpu = @(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ', '; $gb = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
  $pc = @{ laptop = [bool](Get-CimInstance Win32_Battery); gpu = $gpu; gaming = $gpu -match 'GeForce|Radeon RX|Arc\S* [AB]\d'; gb = $gb }; $pc.weak = $gb -lt 8 -or ($gb -le 8 -and -not $pc.gaming)
  $d = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$env:SystemDrive'"; $full = [math]::Round(100 - 100 * $d.FreeSpace / $d.Size)
  Out @{ picks = @(Picks $pc | Where-Object { $_ }); note = $(if ($full -ge 90) { "Worth doing first: your Windows drive is $full% full, which slows Windows down and makes updates fail. Settings > Tools in duskscape. can find what is using the space." } else { '' }) }
}

if ($Apps -or $Remove) {
  $failed = @()
  foreach ($id in $Remove.Split(',')) { if ($id -and $Bloat.Contains($id)) { try { Get-AppxPackage -Name $id | Remove-AppxPackage } catch { $failed += $id } } }
  $have = @(Get-AppxPackage | Where-Object { $Bloat.Contains($_.Name) } | Sort-Object Name -Unique | ForEach-Object { @{ id = $_.Name; name = $Bloat[$_.Name] } })
  Out @{ apps = $have; failed = @($failed) }
}

if ($Hardware) {
  $cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()
  $ram = @(Get-CimInstance Win32_PhysicalMemory); $gb = [math]::Round(($ram | Measure-Object Capacity -Sum).Sum / 1GB)
  $mhz = ($ram | Measure-Object ConfiguredClockSpeed -Maximum).Maximum; $ddr = @{ 26 = 'DDR4'; 34 = 'DDR5' }[[int]$ram[0].SMBIOSMemoryType]
  $slots = (Get-CimInstance Win32_PhysicalMemoryArray | Measure-Object MemoryDevices -Sum).Sum
  $gpus = @(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Virtual|Basic|Remote|Parsec|Meta' } | ForEach-Object { $_.Name })
  $board = Get-CimInstance Win32_BaseBoard; $bios = Get-CimInstance Win32_BIOS
  $laptop = [bool](Get-CimInstance Win32_Battery)
  $sys = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$env:SystemDrive'"; $full = [math]::Round(100 - 100 * $sys.FreeSpace / $sys.Size)
  $hdd = $false; try { $part = Get-Partition -DriveLetter $env:SystemDrive[0]; $hdd = (Get-PhysicalDisk | Where-Object { $_.DeviceId -eq $part.DiskNumber }).MediaType -eq 'HDD' } catch {}
  $tips = @()
  function Tip($kind, $title, $text) { $script:tips += @{ kind = $kind; title = $title; text = $text } }   # kind: do = worth doing, care = real gain but read the warning, info
  $bios_how = 'Restart, and tap Delete or F2 as the PC starts to open the BIOS.'
  if ($hdd) { Tip 'do' 'Windows is on a hard disk' 'Moving Windows to an SSD is the biggest speed-up this PC can get: start-up, loading and everything else.' }
  if ($full -ge 90) { Tip 'do' "Your Windows drive is $full% full" 'Windows slows down and updates fail when the drive is nearly full. Settings > Tools in duskscape. can find what is using the space.' }
  if ($gb -lt 16) { Tip 'do' "This PC has $gb GB of memory" '16 GB is the comfortable amount for current games and for having a browser open beside them.' }
  if (($ddr -eq 'DDR4' -and $mhz -le 2666) -or ($ddr -eq 'DDR5' -and $mhz -le 4800)) {
    Tip 'do' "Memory is running at $mhz MHz, the basic speed" "Most $ddr memory is sold faster than that, and only reaches its real speed once its profile is switched on. $bios_how Look for XMP, EXPO or DOCP, choose profile 1, save and exit. If the PC will not start afterwards it resets itself after a few tries, or you turn the profile off again. This is the best free boost on most desktops."
  } elseif ($ddr -and $mhz) { Tip 'info' "Memory is running at $mhz MHz" "That is above the basic $ddr speed, so its fast profile (XMP or EXPO) looks to be switched on already." }
  if ($ram.Count -eq 1 -and -not $laptop) { Tip 'do' 'Only one memory stick is fitted' 'Two matching sticks work as a pair (dual channel) and give noticeably higher frame rates than one stick of the same total size.' }
  elseif ($ram.Count -eq 2 -and $slots -eq 4) { Tip 'info' 'Two memory sticks in a four-slot board' 'They should sit in the 2nd and 4th slots counted from the processor (often labelled A2 and B2) to work as a pair. Worth a look next time the case is open.' }
  if ($laptop) { Tip 'info' 'This is a laptop' 'Play plugged in, with the power mode set to Best performance, and keep the vents clear. Overclocking is not worth it on a laptop: heat is the limit.' }
  else {
    if ($cpu -match 'Ryzen') { Tip 'care' 'Processor: Precision Boost Overdrive' "Your $cpu can be pushed a little by its own built-in feature. $bios_how Find Precision Boost Overdrive (PBO) and set it to Enabled. It runs hotter, so only with a good cooler. Gain: a few percent." }
    elseif ($cpu -match 'i\d-\d+K|Ultra \d \d+K') { Tip 'care' 'Processor: unlocked, can be overclocked' "Your $cpu allows overclocking in the BIOS, but on recent Intel chips the gain is small and the heat is large. Switch on the memory profile first; that matters more." }
    else { Tip 'info' 'Processor: nothing to overclock' "Your $cpu is not an overclocking model. Nothing is being left on the table here." }
  }
  foreach ($g in $gpus) {
    if ($g -match 'NVIDIA|GeForce') { Tip 'do' "Graphics: $g" 'Keep the driver current through the NVIDIA app. In NVIDIA Control Panel, Manage 3D settings, set Power management mode to Prefer maximum performance.' }
    elseif ($g -match 'Radeon|AMD') { Tip 'do' "Graphics: $g" 'Keep the driver current through AMD Software (Adrenalin).' }
  }
  if ($gpus -match 'NVIDIA|GeForce|Radeon RX' -and -not $laptop) { Tip 'care' 'Graphics card overclock' 'MSI Afterburner (free) can raise the card''s clock speed for roughly 3 to 8% more frames. Go up in small steps and test a game each time; if the picture glitches or the game crashes, step back. A wrong value does not damage the card, it only crashes, but never raise the voltage.' }
  if ($gpus.Count -ge 2 -and ($gpus -match 'NVIDIA|GeForce|Radeon RX|Arc A|Arc B') -and ($gpus -match 'Intel\(R\) (UHD|Iris|Graphics)|AMD Radeon\(TM\) Graphics|Radeon Graphics$')) {
    Tip 'do' 'Two graphics chips: games should use the fast one' 'This PC has a built-in graphics chip as well as the graphics card. A game left on the built-in one can run at half the frame rate or worse. Settings > System > Display > Graphics: add each game, choose Options, then High performance.' }
  Tip 'info' 'Check your screen''s refresh rate' 'A 144 Hz screen left at 60 Hz wastes half of it. Settings > Display > Advanced display, and pick the highest refresh rate in the list.'
  Tip 'info' 'Fewer startup apps' 'Each app that opens with Windows slows sign-in and keeps using memory. Startup apps, on the Tweaks page, shows them; switch off what you do not need straight away.'
  $age = ((Get-Date) - $bios.ReleaseDate).Days
  if ($age -gt 730) { Tip 'info' "BIOS is from $($bios.ReleaseDate.ToString('MMMM yyyy'))" "A newer one from $($board.Manufacturer) can fix stability and memory problems, but only update if something is wrong or a new part needs it. A power cut during the update can leave the board unable to start." }
  Out @{ pc = @{ cpu = $cpu; memory = "$gb GB$(if ($ddr) { " $ddr" }), $($ram.Count) stick(s), $mhz MHz"; graphics = ($gpus -join ', '); board = "$($board.Manufacturer) $($board.Product)"; laptop = $laptop }; tips = $tips }
}
