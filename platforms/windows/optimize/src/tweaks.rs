//! What each switch changes. The registry facts come from Win11Debloat, WinUtil and Sophia Script (see THIRD-PARTY.md).
//!
//! Every value belongs to one switch only, and an action may never be removed in a later version:
//! people who turned it on could no longer turn it off.
use crate::Val;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Root {
    /// HKEY_CURRENT_USER, writable without administrator rights.
    User,
    /// HKEY_CURRENT_USER below `Software\Policies`, which only an administrator may write.
    UserPolicy,
    /// HKEY_LOCAL_MACHINE.
    Machine,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Data {
    /// The value does not exist.
    None,
    Num(u32),
    Text(&'static str),
}
impl Data {
    pub fn val(self) -> Val {
        match self {
            Data::None => Val::Absent,
            Data::Num(n) => Val::Raw(4, n.to_le_bytes().to_vec()),
            Data::Text(s) => Val::Raw(1, s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Reg {
        root: Root,
        path: &'static str,
        name: &'static str,
        on: Data,
        /// What Windows ships with, used when the switch was on before we first saw it.
        default: Data,
    },
    /// One item of a text such as `A=1;B=0;` in the user's registry. The other items belong to somebody else.
    Item { path: &'static str, name: &'static str, item: &'static str, on: &'static str },
    /// What Windows' File Explorer remembers about single folders is put aside.
    Views,
    /// Start type of a service: 2 automatic, 3 manual, 4 disabled.
    Service { name: &'static str, on: u32, default: u32 },
    /// A scheduled task to disable. `{user}` is the name of the user; a switch with such a task belongs to a program,
    /// so it is there only when the program has the task.
    Task(&'static str),
    /// Inter in place of Segoe UI, see font.rs.
    Font,
    /// Folders of developer tools left out of the Windows index, see scope.rs.
    Scope,
}

/// When the change is visible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    Now,
    Restart,
}

#[derive(Clone, Copy, Debug)]
pub struct Tweak {
    pub id: &'static str,
    pub group: &'static str,
    /// Part of the basic optimization: no everyday function is lost.
    pub basic: bool,
    pub after: After,
    /// The first Windows build that has the feature.
    pub min_build: u32,
    pub actions: &'static [Action],
}

use Action::{Font, Scope, Service, Task, Views};
use After::{Now, Restart};
use Data::{None as Unset, Num, Text};

const fn user(path: &'static str, name: &'static str, on: u32, default: Data) -> Action {
    Action::Reg { root: Root::User, path, name, on: Num(on), default }
}
const fn user_policy(path: &'static str, name: &'static str, on: u32) -> Action {
    Action::Reg { root: Root::UserPolicy, path, name, on: Num(on), default: Unset }
}
const fn machine(path: &'static str, name: &'static str, on: u32) -> Action {
    Action::Reg { root: Root::Machine, path, name, on: Num(on), default: Unset }
}
const fn text(root: Root, path: &'static str, name: &'static str, on: &'static str, default: Data) -> Action {
    Action::Reg { root, path, name, on: Text(on), default }
}
const fn tweak(group: &'static str, id: &'static str, basic: bool, after: After, min_build: u32, actions: &'static [Action]) -> Tweak {
    Tweak { id, group, basic, after, min_build, actions }
}

const DOWNLOADS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FolderTypes\{885a186e-a440-4ada-812b-db871b942259}\TopViews\{00000000-0000-0000-0000-000000000000}";
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const CONTENT: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const CLOUD: &str = r"SOFTWARE\Policies\Microsoft\Windows\CloudContent";
const AI: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI";
const EDGE: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const CHROME: &str = r"SOFTWARE\Policies\Google\Chrome";
const PAINT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint";
const COPILOT: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot";
const DATA: &str = r"SOFTWARE\Policies\Microsoft\Windows\DataCollection";
const SEARCH: &str = r"Software\Microsoft\Windows\CurrentVersion\SearchSettings";

pub const TWEAKS: &[Tweak] = &[
    // Artificial intelligence
    tweak("ai", "copilot", true, Restart, 0, &[
        machine(COPILOT, "TurnOffWindowsCopilot", 1),
        user_policy(COPILOT, "TurnOffWindowsCopilot", 1),
        user(ADVANCED, "ShowCopilotButton", 0, Unset),
        user(ADVANCED, "CopilotPWAPin", 0, Unset),
        user(ADVANCED, "TaskbarCompanion", 0, Unset),
        user(ADVANCED, "ShowCopilotNudges", 0, Unset),
        machine(CLOUD, "DisableCopilotPinScreen", 1),
        text(Root::Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked", "{CB3B0003-8088-4EDE-8769-8B354AB2FF8C}", "", Unset),
    ]),
    tweak("ai", "recall", true, Restart, 26100, &[
        machine(AI, "DisableAIDataAnalysis", 1),
        user_policy(AI, "DisableAIDataAnalysis", 1),
        machine(AI, "AllowRecallEnablement", 0),
        machine(AI, "TurnOffSavingSnapshots", 1),
        user(ADVANCED, "RecallPin", 0, Unset),
    ]),
    tweak("ai", "clicktodo", true, Restart, 26100, &[machine(AI, "DisableClickToDo", 1), user_policy(AI, "DisableClickToDo", 1)]),
    tweak("ai", "aiservice", true, Restart, 26100, &[Service { name: "WSAIFabricSvc", on: 3, default: 2 }]),
    tweak("ai", "appai", false, Now, 0, &[
        machine(PAINT, "DisableCocreator", 1),
        machine(PAINT, "DisableGenerativeFill", 1),
        machine(PAINT, "DisableImageCreator", 1),
        machine(PAINT, "DisableGenerativeErase", 1),
        machine(PAINT, "DisableRemoveBackground", 1),
        machine(r"SOFTWARE\Policies\WindowsNotepad", "DisableAIFeatures", 1),
    ]),
    tweak("ai", "browserai", false, Now, 0, &[
        machine(EDGE, "CopilotCDPPageContext", 0),
        machine(EDGE, "CopilotPageContext", 0),
        machine(EDGE, "HubsSidebarEnabled", 0),
        machine(EDGE, "Microsoft365CopilotChatIconEnabled", 0),
        machine(EDGE, "EdgeHistoryAISearchEnabled", 0),
        machine(EDGE, "ComposeInlineEnabled", 0),
        machine(EDGE, "GenAILocalFoundationalModelSettings", 1),
        machine(EDGE, "NewTabPageBingChatEnabled", 0),
        machine(EDGE, "BuiltInAIAPIsEnabled", 0),
        machine(EDGE, "AIGenThemesEnabled", 0),
        machine(CHROME, "AIModeSettings", 1),
        machine(CHROME, "GeminiSettings", 1),
        machine(CHROME, "GenAILocalFoundationalModelSettings", 1),
        machine(CHROME, "HelpMeWriteSettings", 2),
        machine(CHROME, "HistorySearchSettings", 2),
        machine(CHROME, "TabCompareSettings", 2),
        machine(CHROME, "CreateThemesSettings", 2),
        machine(CHROME, "DevToolsGenAiSettings", 2),
    ]),
    // Privacy
    tweak("privacy", "telemetry", true, Restart, 0, &[
        // 0 works in Enterprise and Education; Home and Pro treat it as 1, the required minimum.
        machine(DATA, "AllowTelemetry", 0),
        machine(r"SOFTWARE\Policies\Microsoft\Windows\AppCompat", "AITEnable", 0),
        user(r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0, Num(1)),
        Service { name: "DiagTrack", on: 4, default: 2 },
        Task(r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser"),
        Task(r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser Exp"),
        Task(r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator"),
        Task(r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip"),
        Task(r"\Microsoft\Windows\Autochk\Proxy"),
        Task(r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector"),
    ]),
    tweak("privacy", "activity", true, Restart, 0, &[
        machine(r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", 0),
        machine(r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", 0),
        user(ADVANCED, "Start_TrackProgs", 0, Num(1)),
    ]),
    tweak("privacy", "adid", true, Now, 0, &[
        user(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0, Num(1)),
        user(r"Control Panel\International\User Profile", "HttpAcceptLanguageOptOut", 1, Unset),
    ]),
    tweak("privacy", "feedback", true, Now, 0, &[
        user(r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", 0, Unset),
        machine(DATA, "DoNotShowFeedbackNotifications", 1),
    ]),
    tweak("privacy", "typing", true, Now, 0, &[
        user(r"Software\Microsoft\Input\TIPC", "Enabled", 0, Num(1)),
        user(r"Software\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", 1, Unset),
        user(r"Software\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", 1, Unset),
        user(r"Software\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts", 0, Num(1)),
        user(r"Software\Microsoft\Personalization\Settings", "AcceptedPrivacyPolicy", 0, Num(1)),
    ]),
    tweak("privacy", "speech", false, Now, 0, &[user(r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", 0, Num(1))]),
    tweak("privacy", "errors", false, Restart, 0, &[Service { name: "WerSvc", on: 4, default: 3 }]),
    tweak("privacy", "location", false, Restart, 0, &[machine(r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors", "DisableLocation", 1)]),
    // Ads and suggestions
    tweak("ads", "startads", true, Now, 0, &[
        user(CONTENT, "SubscribedContent-338388Enabled", 0, Num(1)),
        user(CONTENT, "SystemPaneSuggestionsEnabled", 0, Num(1)),
        user(ADVANCED, "Start_IrisRecommendations", 0, Num(1)),
        user(ADVANCED, "Start_AccountNotifications", 0, Num(1)),
        machine(r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "HideRecommendedPersonalizedSites", 1),
    ]),
    tweak("ads", "websearch", true, Restart, 0, &[
        user_policy(r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1),
        user(r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled", 0, Unset),
        user(SEARCH, "IsDynamicSearchBoxEnabled", 0, Num(1)),
        user(SEARCH, "IsStoreSuggestionsEnabled", 0, Num(1)),
    ]),
    tweak("ads", "tips", true, Now, 0, &[
        user(CONTENT, "SubscribedContent-338389Enabled", 0, Num(1)),
        user(CONTENT, "SoftLandingEnabled", 0, Num(1)),
        user(CONTENT, "SubscribedContent-310093Enabled", 0, Num(1)),
        user(r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled", 0, Num(1)),
        user(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\Windows.SystemToast.Suggested", "Enabled", 0, Num(1)),
        user(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\Windows.SystemToast.BackupReminder", "Enabled", 0, Num(1)),
    ]),
    tweak("ads", "settingsads", true, Now, 0, &[
        user(CONTENT, "SubscribedContent-338393Enabled", 0, Num(1)),
        user(CONTENT, "SubscribedContent-353694Enabled", 0, Num(1)),
        user(CONTENT, "SubscribedContent-353696Enabled", 0, Num(1)),
        user(CONTENT, "SubscribedContent-353698Enabled", 0, Num(1)),
        user(r"Software\Microsoft\Windows\CurrentVersion\SystemSettings\AccountNotifications", "EnableAccountNotifications", 0, Num(1)),
        machine(CLOUD, "DisableConsumerAccountStateContent", 1),
    ]),
    tweak("ads", "lockscreen", true, Now, 0, &[
        user(CONTENT, "SubscribedContent-338387Enabled", 0, Num(1)),
        user(CONTENT, "RotatingLockScreenOverlayEnabled", 0, Num(1)),
    ]),
    tweak("ads", "autoapps", true, Now, 0, &[
        user(CONTENT, "SilentInstalledAppsEnabled", 0, Num(1)),
        user(CONTENT, "PreInstalledAppsEnabled", 0, Num(1)),
        user(CONTENT, "OemPreInstalledAppsEnabled", 0, Num(1)),
        machine(CLOUD, "DisableWindowsConsumerFeatures", 1),
    ]),
    tweak("ads", "explorerads", true, Now, 0, &[
        user(ADVANCED, "ShowSyncProviderNotifications", 0, Num(1)),
        user(r"Software\Microsoft\Windows\CurrentVersion\CDP", "EnablePromotionalAppsForShare", 0, Unset),
    ]),
    tweak("ads", "edgeads", false, Now, 0, &[
        machine(EDGE, "NewTabPageContentEnabled", 0),
        machine(EDGE, "NewTabPageHideDefaultTopSites", 1),
        machine(EDGE, "EdgeShoppingAssistantEnabled", 0),
        machine(EDGE, "ShowRecommendationsEnabled", 0),
        machine(EDGE, "ShowMicrosoftRewards", 0),
        machine(EDGE, "SpotlightExperiencesAndRecommendationsEnabled", 0),
        machine(EDGE, "DefaultBrowserSettingsCampaignEnabled", 0),
        machine(EDGE, "PersonalizationReportingEnabled", 0),
        machine(EDGE, "UserFeedbackAllowed", 0),
        machine(EDGE, "WalletDonationEnabled", 0),
        machine(EDGE, "HideFirstRunExperience", 1),
    ]),
    // Running in the background
    tweak("background", "widgets", true, Restart, 22000, &[machine(r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", 0)]),
    tweak("background", "edgebackground", true, Restart, 0, &[machine(EDGE, "StartupBoostEnabled", 0), machine(EDGE, "BackgroundModeEnabled", 0)]),
    tweak("background", "delivery", true, Restart, 0, &[machine(r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", 0)]),
    tweak("background", "maps", true, Restart, 0, &[
        Service { name: "MapsBroker", on: 3, default: 2 },
        Task(r"\Microsoft\Windows\Maps\MapsToastTask"),
    ]),
    tweak("background", "powertoys", true, Restart, 0, &[
        Task(r"\PowerToys\Autorun for {user}"),
        // Without it PowerToys makes its task again when somebody opens it.
        user_policy(r"Software\Policies\PowerToys", "ConfigureRunAtStartup", 0),
    ]),
    tweak("background", "startupdelay", true, Restart, 0, &[
        user(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "Startupdelayinmsec", 0, Unset),
        user(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "WaitForIdleState", 0, Unset),
    ]),
    // Files already in OneDrive stay there; `onedrive.rs` brings them back.
    tweak("background", "onedrivefolders", false, Now, 0, &[machine(r"SOFTWARE\Policies\Microsoft\OneDrive", "KFMBlockOptIn", 1)]),
    tweak("background", "storeapps", false, Restart, 0, &[
        // 2: no Store app may run in the background, whatever the user set for it.
        machine(r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground", 2),
        user(r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", 1, Unset),
        user(r"Software\Microsoft\Windows\CurrentVersion\Search", "BackgroundAppGlobalToggle", 0, Unset),
    ]),
    tweak("background", "gamedvr", false, Restart, 0, &[
        user(r"System\GameConfigStore", "GameDVR_Enabled", 0, Num(1)),
        user(r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 0, Num(1)),
        machine(r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR", 0),
    ]),
    tweak("background", "indexing", false, Restart, 0, &[Service { name: "WSearch", on: 4, default: 2 }]),
    // Not basic until it has been seen working on real Windows.
    // After `indexing`: undoing everything has to start the service before the rules can go.
    tweak("background", "calmindex", false, Restart, 0, &[
        // Processor 5 is below normal and 1 idle, disk 1 is low.
        machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchIndexer.exe\PerfOptions", "CpuPriorityClass", 5),
        machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchIndexer.exe\PerfOptions", "IoPriority", 1),
        machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchProtocolHost.exe\PerfOptions", "CpuPriorityClass", 1),
        machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchProtocolHost.exe\PerfOptions", "IoPriority", 1),
        machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchFilterHost.exe\PerfOptions", "CpuPriorityClass", 1),
        machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchFilterHost.exe\PerfOptions", "IoPriority", 1),
        Scope,
    ]),
    tweak("background", "vendorapps", false, Restart, 0, &[
        machine(r"SOFTWARE\Policies\Microsoft\Windows\Device Metadata", "PreventDeviceMetadataFromNetwork", 1),
        machine(r"SYSTEM\CurrentControlSet\Control\Session Manager", "DisableWpbtExecution", 1),
    ]),
    tweak("background", "sleepnetwork", false, Restart, 0, &[
        machine(r"SOFTWARE\Policies\Microsoft\Power\PowerSettings\f15576e8-98b7-4186-b944-eafa664402d9", "ACSettingIndex", 0),
        machine(r"SOFTWARE\Policies\Microsoft\Power\PowerSettings\f15576e8-98b7-4186-b944-eafa664402d9", "DCSettingIndex", 0),
    ]),
    // Look and control
    // Not for Windows 10: it has no Segoe UI Variable, and the change was made for the fonts of 11.
    tweak("comfort", "font", false, Restart, 22000, &[Font]),
    tweak("comfort", "transparency", false, Now, 0, &[user(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", 0, Num(1))]),
    tweak("comfort", "animations", false, Restart, 0, &[
        text(Root::User, r"Control Panel\Desktop\WindowMetrics", "MinAnimate", "0", Text("1")),
        user(ADVANCED, "TaskbarAnimations", 0, Num(1)),
    ]),
    tweak("comfort", "extensions", false, Now, 0, &[user(ADVANCED, "HideFileExt", 0, Num(1))]),
    // Windows stops guessing the kind of a folder from its files, forgets the views it has saved and does not
    // group Downloads by date. The last part is from Sophia Script.
    tweak("comfort", "sameview", false, Restart, 0, &[
        Views,
        text(Root::User, r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell", "FolderType", "NotSpecified", Unset),
        text(Root::User, DOWNLOADS, "ColumnList", "System.Null", Unset),
        text(Root::User, DOWNLOADS, "GroupBy", "System.Null", Unset),
        user(DOWNLOADS, "LogicalViewMode", 1, Unset),
        text(Root::User, DOWNLOADS, "Name", "NoName", Unset),
        user(DOWNLOADS, "Order", 0, Unset),
        text(Root::User, DOWNLOADS, "PrimaryProperty", "System.ItemNameDisplay", Unset),
        text(Root::User, DOWNLOADS, "SortByList", "prop:System.ItemNameDisplay", Unset),
    ]),
    // 3: open windows only, without tabs of Edge and other programs that hand theirs over.
    tweak("comfort", "alttab", false, Now, 19042, &[user(ADVANCED, "MultiTaskingAltTabFilter", 3, Unset)]),
    tweak("comfort", "classicmenu", false, Restart, 22000, &[
        text(Root::User, r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32", "", "", Unset),
        text(Root::User, r"Software\Classes\CLSID\{51668040-5e31-4023-bbe3-149163bd80f1}\InprocServer32", "", "", Unset),
    ]),
    tweak("comfort", "endtask", false, Now, 22631, &[user(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", 1, Unset)]),
    tweak("comfort", "stickykeys", false, Restart, 0, &[text(Root::User, r"Control Panel\Accessibility\StickyKeys", "Flags", "506", Text("510"))]),
    tweak("comfort", "mouse", false, Restart, 0, &[
        text(Root::User, r"Control Panel\Mouse", "MouseSpeed", "0", Text("1")),
        text(Root::User, r"Control Panel\Mouse", "MouseThreshold1", "0", Text("6")),
        text(Root::User, r"Control Panel\Mouse", "MouseThreshold2", "0", Text("10")),
    ]),
    // DirectX 10 and 11 games in a window or without borders get the faster way to the screen. Since Windows 11 22H2.
    tweak("comfort", "windowedgames", false, Now, 22621, &[Action::Item {
        path: r"Software\Microsoft\DirectX\UserGpuPreferences",
        name: "DirectXUserGlobalSettings",
        item: "SwapEffectUpgradeEnable",
        on: "1",
    }]),
    tweak("comfort", "faststartup", false, Restart, 0, &[Action::Reg { root: Root::Machine, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", name: "HiberbootEnabled", on: Num(0), default: Num(1) }]),
    tweak("comfort", "longpaths", false, Restart, 0, &[Action::Reg { root: Root::Machine, path: r"SYSTEM\CurrentControlSet\Control\FileSystem", name: "LongPathsEnabled", on: Num(1), default: Num(0) }]),
];

pub fn find(id: &str) -> Option<&'static Tweak> {
    TWEAKS.iter().find(|t| t.id == id)
}

/// Preinstalled apps we offer to remove: name and package, the ones hardly anybody misses first.
/// Not here: the Store, Terminal, Photos, Notepad, Calculator, Edge, Get Help and Xbox sign-in, which Windows or games need.
pub const APPS: &[(&str, &str)] = &[
    ("Copilot", "Microsoft.Copilot"),
    ("Bing Search", "Microsoft.BingSearch"),
    ("Microsoft 365 Copilot", "Microsoft.MicrosoftOfficeHub"),
    ("Clipchamp", "Clipchamp.Clipchamp"),
    ("News", "Microsoft.BingNews"),
    ("Solitaire & Casual Games", "Microsoft.MicrosoftSolitaireCollection"),
    ("Feedback Hub", "Microsoft.WindowsFeedbackHub"),
    ("Dev Home", "Microsoft.Windows.DevHome"),
    ("Power Automate", "Microsoft.PowerAutomateDesktop"),
    ("Tips", "Microsoft.Getstarted"),
    ("Family", "MicrosoftCorporationII.MicrosoftFamily"),
    ("Maps", "Microsoft.WindowsMaps"),
    ("LinkedIn", "7EE7776C.LinkedInforWindows"),
    ("Weather", "Microsoft.BingWeather"),
    ("To Do", "Microsoft.Todos"),
    ("Teams", "MSTeams"),
    ("Outlook", "Microsoft.OutlookForWindows"),
    ("Quick Assist", "MicrosoftCorporationII.QuickAssist"),
    ("Sticky Notes", "Microsoft.MicrosoftStickyNotes"),
    ("Sound Recorder", "Microsoft.WindowsSoundRecorder"),
    ("Media Player", "Microsoft.ZuneMusic"),
    ("Phone Link", "Microsoft.YourPhone"),
    ("Xbox", "Microsoft.GamingApp"),
];
