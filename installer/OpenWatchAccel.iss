; OpenWatch Accel Windows Installer Script (Inno Setup 6)
; Build via: installer\build_installer.ps1

#ifndef AppVersion
  #define AppVersion "2.3.1"
#endif
#ifndef StageDir
  #define StageDir "..\_installer_stage"
#endif
#ifndef OutputDir
  #define OutputDir ".."
#endif
#ifndef IconFile
  #define IconFile "..\ow_launcher_ui\assets\app_icon.ico"
#endif

#define AppName "OpenWatch 一键加速启动器"
#define AppExeName "OpenWatch_一键启动器.exe"
#define AppPublisher "HikigayaHachiman0211 (OpenWatch-Accel)"
#define AppURL "https://github.com/HikigayaHachiman0211/OpenWatch-Accel"

[Setup]
AppId={{8D6B2A1E-5B7F-4D3A-9C18-2E7A50C4B891}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} v{#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
DefaultDirName={localappdata}\OpenWatchAccel
DefaultGroupName={#AppName}
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=yes
AllowNoIcons=yes
LicenseFile=DISCLAIMER_ZH.txt
OutputDir={#OutputDir}
OutputBaseFilename=OpenWatch_一键加速启动器_安装包_v{#AppVersion}
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName} v{#AppVersion}
WizardStyle=modern
WizardImageFile=assets\wizard_side.bmp
WizardSmallImageFile=assets\wizard_small.bmp
WizardImageStretch=yes
Compression=lzma2/max
SolidCompression=yes
LZMAUseSeparateProcess=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}.0
VersionInfoDescription={#AppName} 安装程序
VersionInfoProductName={#AppName}

[Languages]
Name: "chinesesimp"; MessagesFile: "ChineseSimplified.isl"

[Messages]
chinesesimp.BeveledLabel=OpenWatch-Accel 开源免费项目 · 仅供学习与技术研究

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式（推荐）"; GroupDescription: "快捷方式选项:"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\{#AppExeName}"
Name: "{group}\小白极速开玩指南"; Filename: "{app}\小白极速开玩指南.md"
Name: "{group}\卸载 {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "立即运行 {#AppName}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\accelerator_adapt\state"
Type: files; Name: "{app}\openwatch_launcher_config.json"
