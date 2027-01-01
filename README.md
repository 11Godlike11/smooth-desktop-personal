# Smooth Desktop Personal

Windows 11 x64 自用版 · 1.1.16 · 2027-01-02

用 Smooth 显示任务栏、开始菜单、Win+Tab 任务视图与 Alt+Tab 窗口切换器。保留 Explorer 和 Windows 虚拟桌面。WinRust 的文件管理器和任务管理器按需在单独的进程中运行。

快速搜索和开始菜单会在输入法选字时更新结果。托盘中同一应用的多个图标可以分别固定。剪贴板历史会跳过识别出的私钥和带密码的链接，仍建议避免复制敏感内容。

在快速搜索或开始菜单里输入 `app:chrome`、`file:合同`、`folder:资料` 或 `.pdf:发票`，可以只找应用、文件、文件夹或指定后缀。中文界面也可输入 `文件夹：资料`。用滚轮浏览更多结果，或用方向键选择。文件结果最多显示 100 条，范围取决于 Windows 索引或 Everything。

在设置中搜索“最大化窗口四周留出间距”，开启后按“与屏幕边缘的距离”留白。用滚轮调音量时可开启“反转音量滚轮方向”。两项默认关闭。

在内置文件管理器中，把标签拖到文件列表左半边或右半边并松开，即可并排查看两个文件夹。拖动中间的分隔线调整宽度。关闭一侧最后一个标签即可恢复单栏。

可从开始菜单或搜索结果把应用拖到桌面或文件夹，创建快捷方式。若把应用图标的滚轮动作设为调节音量，Ctrl + 单击图标可切换该应用的静音状态。

在设置中搜索“仅在播放媒体时显示胶囊”可按播放状态自动隐藏主页胶囊。默认关闭，保留原有排列。音量、截图等临时提示仍会显示。

开启媒体功能后，可在搜索框输入“暂停”“播放”“上一首”或“下一首”，也可加上播放器名（如 `pause Spotify`）。输入框支持双击选词、三击全选。

把程序、应用快捷方式或 Steam 游戏快捷方式拖到 Windows 徽标上即可固定到开始菜单。稍作停留会展开菜单，也可以直接放到已展开的开始菜单中。拖到任务栏应用区仍按落点固定到任务栏。“设置 → 应用和窗口”可关闭指向应用图标时的高亮。

## 从旧版升级

1.1.0 和 1.0.6 均可在“设置 → 关于”检查更新，或等待自动更新。原来放在应用图标左边或右边的徽标会在同侧拆成独立胶囊。此后，单独拖动它不会移动整组应用。

从 1.0.6 首次升级会把旧版的“关闭底板”和 Smooth 徽标切换为常显底板和 Windows 11 徽标。你可以在设置里改回去，之后会记住选择。已有的自选图片会保留。

1.0.5-personal.1 需要手动升级一次。先退出旧版和两个内置工具，保留 `%LOCALAPPDATA%\Smooth Desktop Personal` 下的配置。便携版可将新包解压到新目录。若之前安装到了用户目录，请在退出后将新 EXE 替换到原安装路径，保留原有文件名和开机启动路径。

## 调整任务栏

- **面板和动画**　托盘、开始菜单、日历、快捷设置、主胶囊和各个组件都从对应按钮向屏幕内侧展开。底部任务栏的面板显示在上方，其他三边随位置调整。图标不让位，旧配置也自动生效。面板按大小调整开合时长，内容随圆角边框缩放裁切，不用淡入淡出。途中再点会按当前速度减速转向，收回用时随剩余距离缩短。速度可在“设置 → 外观 → 动画”调整。
- **高度与位置**　“设置 → 任务栏”可选“统一胶囊高度”。锁定布局时会按显示器记住中间主胶囊的位置，在空间足够时保持位置不变。
- **底板**　在“设置 → 任务栏”选择“任务栏底板 → 始终”，打开“保留独立胶囊”。整条底板填满胶囊之间和屏幕边缘的空隙。只想在窗口最大化时铺满，可以选“窗口最大化时”。真正全屏的游戏和视频仍可覆盖任务栏。
- **排序**　关闭“锁定布局”，直接按住 Win 徽标拖到左、中、右任一区域，看到落点轮廓后松手。无需按 Shift。也可在“设置 → 任务栏组件 → ‘开始’按钮”指定区域。拖应用图标可排列应用，按住 Shift 再拖图标可移动整个胶囊。未固定的应用也能记住相对位置，关闭后不占空位。
- **开始菜单**　在“设置 → 开始和搜索”直接点选徽标。可选 Windows 11、Windows 10、单色方格、Smooth 或本地图片。再点一次已选的图片可换图。使用内置开始菜单时，点击徽标会从它的位置向任务栏外展开，关闭时收回原位。应用图标和通用胶囊保持可见。右键点击徽标仍打开系统快捷菜单。单按 Win 键可单独选择展开位置。若启用了“使用 Windows 的‘开始’菜单”，请先关闭它。
- **时间和日期**　在“设置 → 任务栏组件 → 时钟和状态”选字号和字重。时间格式可填 `HH:mm`、`HH:mm:ss` 或 `tt h:mm`。将日期设为“自定义日期”后可填 `yyyy-MM-dd ddd` 或 `M月d日 dddd`。横向任务栏同时显示两项时可以改成双行或交换顺序。“单击时钟时打开”可选主页或日历。两者都跟随时钟所在的状态胶囊，点击通用胶囊仍从原位展开。
- **电池图标**　在有电池的设备上，打开“设置 → 任务栏组件 → 时钟和状态”并显示电池，可选经典、圆环或圆角。
- **电表组件**　在“设置 → 任务栏组件”或“设置 → 天气和账户”中启用“电表”，可填电表蓝牙 MAC/表号直接由 Smooth 原生蓝牙独立抄表（支持选填米家温湿度计 MiBeacon 被动监听），也可填本地或 Tailscale 服务地址远程查看。任务栏实时显示剩余电量与功率，点击展开 24 小时功率曲线、预计可用时长、室内温湿度及快捷抄表/充值入口。
- **通知**　新通知默认在右下角单独显示，避开任务栏。原先选“胶囊”的配置会自动切换到右下角，并启用“隐藏 Windows 的通知横幅”。原先指定的角落或关闭状态保留。在“设置 → 通知 → 显示新通知”可选四个角落或关闭。来电、闹钟和需要操作的系统提醒仍由 Windows 显示。若 Windows 拒绝通知读取权限，Smooth 会保留系统横幅。验证码复制和截图拖放仍在原来的位置。
- **托盘**　有底板时，固定的托盘图标直接排在底板上。点箭头查看其余图标，关闭箭头后，只有在固定项放不下时才出现 `+N`，点击可查看这 N 项。隐藏底板时，图标共用一块小圆角背景，方便在不同壁纸上辨认。

## 中国大陆日历

单击任务栏时钟，在主页周历或完整月历中查看农历、节气和节日。简体中文界面使用公历、且附加历法为关闭或中国农历时默认启用。可在“设置 → 常规 → 中国大陆日历”选择自动、开启或关闭。开启时仍需使用公历主日历。默认周一开始，手动指定的周起始日优先。

- “休”标出通知中的放假日期，“班”标出调休上班日。选中某天看农历和假期进度，点月份旁的“放假通知”打开对应年份的政府原文。没有核实的年份保留农历和节日，不推算调休。
- [放假数据](https://github.com/11Godlike11/smooth-desktop-personal/blob/main/calendar/china.json)逐年记录国务院办公厅通知的文号、政府原文、放假区间和补班日期。此版内置 [2025 年](https://www.forestry.gov.cn/c/www/szxx/594663.jhtml)、[2026 年](https://www.beijing.gov.cn/zhengce/zhengcefagui/202511/t20251104_4258873.html)和 [2027 年](https://www.forestry.gov.cn/lyj/1/szxx/20261105/695102.html)安排。1901 至 2100 年农历、节气按北京时间离线计算，历表可查阅[香港天文台](https://www.hko.gov.hk/tc/gts/time/conversion.htm)。
- 日历启用时，程序启动及之后每 24 小时从自用仓库检查调休数据。主通道为 raw.githubusercontent.com，失败时尝试 api.github.com，不上传日程。校验通过后直接生效，更新失败时沿用缓存或内置数据。可在“设置 → 常规”关闭“每日更新放假调休安排”，它与软件自动更新分开控制。

[春节月历预览](https://github.com/11Godlike11/smooth-desktop-personal/blob/main/docs/calendar-spring.png) · [跨月补班预览](https://github.com/11Godlike11/smooth-desktop-personal/blob/main/docs/calendar-makeup.png)

## 剪贴板与截图

- **Win+V**　在“设置 → 隐私”开启“记住我复制的内容”，再到“设置 → 快捷键”开启 Win+V。默认浮窗靠近输入光标，应用未提供光标位置时跟随鼠标。拖动顶部横条可挪开浮窗。也能将“剪贴板位置”改为鼠标旁、屏幕中间或原胶囊。
- **截图**　Win+Shift+S 和单按 Print Screen 默认沿用 Windows。在“设置 → 快捷键 → 屏幕截图”可分别交给 Smooth。打开任一项后，Smooth 快速设置与搜索中的截图入口也使用内置工具。拖动框选后自动复制，按 Enter 截取整个桌面，按 Esc 或右键取消。初始化失败时回到系统截图工具。“通知”中的截图预览单独控制。
- 内置截图基于 [Smooth Desktop 的截图模块](https://github.com/laroping/smooth-desktop/blob/b4948f02b02fec1c99b6b9ace5eaa161470bc9a3/crates/shell/src/snip.rs)，无需安装第三方截图程序。截图直接写入剪贴板，是否保留历史取决于隐私设置。

[查看剪贴板位置与截图接管设置](https://github.com/11Godlike11/smooth-desktop-personal/blob/main/docs/shortcuts.png)

## 文件预览和触控板

在“设置 → 常规 → 内置桌面工具 → 在文件夹中键入时”选择“筛选文件夹”，即可按文件名中的任意片段筛选当前目录。按 Esc 恢复列表，按 Enter 保留筛选结果。默认仍按前缀定位。用内置文件管理器打开图片或视频时，支持接收目录信息的查看器可以按文件夹排序前后翻页。

在内置文件管理器中选中文件，轻按空格可打开或关闭预览，按住至少 350 毫秒则松手即关。在“设置 → 常规 → 内置桌面工具 → 空格键预览”中可改为仅长按或仅轻按。Windows 原生桌面的空格键行为不变。

精确式触控板手势默认关闭。要使用它，先在 Windows 的触摸板设置中将三指、四指的滑动和点击设为“无”，再打开“设置 → 快捷键 → 触控板手势”。Smooth 不修改系统手势设置。

| 操作 | 三指 | 四指 |
|---|---|---|
| 上滑 | 打开或关闭 Smooth 任务视图 | 开始菜单 |
| 下滑 | 关闭当前面板或显示桌面 | 快速设置 |
| 横滑 | 切换当前桌面窗口，任务视图内移动选择 | 切换原生虚拟桌面 |
| 轻点 | 快速搜索，关闭快速搜索快捷键时打开开始菜单 | 通知 |

## 初次启动

1. 退出正在运行的 Smooth 和 Smooth Desktop，第一次试用时先关掉旧版开机自启。若旧版启用过 Permanent mode（永久模式），请在旧版中关闭该模式，注销后重新登录。先确认 Windows 原生任务栏和 Win+Tab 都能正常使用。
2. 从[自用版正式发布页](https://github.com/11Godlike11/smooth-desktop-personal/releases/latest)下载 win64.zip，完整解压到当前用户可写的文件夹，用普通用户双击 `SmoothDesktopPersonal.exe`。此自编译版本未做代码签名。
3. 欢迎页保留“替换任务栏”。首次使用先让“登录 Windows 时启动”保持关闭。再次运行同一程序可以打开设置。
4. 鼠标移至主、副屏底边，在两角和中间各停留几秒。按 Win+Tab 打开任务视图，新建临时桌面后切换，再关闭测试桌面。最后退出，确认 Windows 任务栏按此前方式工作。

| 操作 | 默认行为 |
|---|---|
| Win+Tab | 接管任务栏时打开或关闭 Smooth 任务视图，松开按键后保持显示 |
| Win+D | 接管任务栏时收起当前虚拟桌面各屏幕上的普通应用窗口，再按还原本次收起的窗口 |
| Win+Ctrl+D | 新建桌面 |
| Win+Ctrl+← / → | 切换桌面 |
| Win+Ctrl+F4 | 关闭当前桌面 |
| Win+E | WinRust 文件管理器。在文件列表中键入文字，默认按前缀定位，可改为筛选，Backspace 后退，Alt+↑ 返回上级目录，Ctrl+F 搜索 |
| Ctrl+Shift+Esc | WinRust 任务管理器 |
| Alt+Space | 快速搜索 |
| Alt+Tab | Smooth 窗口切换器 |

任务视图展示当前桌面的窗口预览和底部桌面条。方向键选择窗口，Enter 激活，Esc 或点击空白处退出。可以直接新建、切换或关闭桌面。关闭当前桌面时，Windows 会把其中的窗口移到相邻桌面。关闭“替换任务栏”或使用预览模式时，Win+Tab 交还给系统。

接管任务栏后，Win+D、“显示桌面”按钮和三指下滑共用同一份还原记录。每个虚拟桌面单独记录。已经最小化或隐藏到托盘的窗口保持原状。没有最小化按钮的特殊窗口、工具浮层和无响应的应用可能留在屏幕上。关闭“替换任务栏”后 Win+D 交还给系统。

应用图标旁边默认显示虚拟桌面圆点。点击当前圆点打开任务视图，点其他圆点直接切换，也可以在圆点上滚动或右键新建、关闭桌面。

要让浏览器等应用也用 WinRust，在“设置 → 常规 → 内置桌面工具”选择内置文件管理器，打开“接管其他应用打开的文件夹”。此选项默认关闭，升级保留原选择。开启后会为常用目录处理“打开文件所在位置”，并尝试接管普通文件夹和磁盘的打开操作。已有自定义打开命令会保留。

有些应用直接启动 Explorer，系统窗口可能先短暂出现。仅在 WinRust 已显示目标目录和指定文件后，才尝试关闭本次新开的单标签窗口。原有窗口、多选、控制面板和打开或保存文件的对话框仍交给 Windows。无法确认结果时保留系统窗口。退出 Smooth 或关闭接管会撤销本程序的临时注册。

在“设置 → 常规”可分别关闭两项内置工具，或选择第三方应用。系统级快捷键在管理员窗口和部分全屏游戏中可能由 Windows 或游戏优先处理。

## 退出与恢复

- 日常退出用“设置 → 关于 → 退出”。只需恢复原生任务栏时，也可在常规设置关闭“替换任务栏”。
- 界面无法操作时，双击同目录的 `Restore-Windows.cmd`，或通过 Win+R 运行带引号的完整程序路径加 ` --restore`。命令会请求正在运行的自用版退出，再恢复任务栏。如果主进程完全无响应，先用 Ctrl+Alt+Delete 进入 Windows 任务管理器结束自用版，再运行恢复命令。
- 恢复前请保留 `%LOCALAPPDATA%\Smooth Desktop Personal` 下的 `taskbar.txt`。它记录了接管前的自动隐藏状态。单独的守护进程会在异常退出时尝试恢复。
- 便携运行时，退出后可删除解压目录。若曾在常规设置中安装到用户目录，请从 Windows 已安装的应用中卸载。配置、列表和 WinRust 数据保存在自用版独立目录。自用版不会自动安装官方更新。
- 仅预览界面可运行 `SmoothDesktopPersonal.exe --try`。该模式保留 Windows 任务栏和快捷键，无法用来验证屏幕触底行为。

## 自动更新和上游同步

- 进入“设置 → 关于”可以检查更新、暂缓安装或关闭自动更新。默认启动约一分钟后检查，之后每六小时检查一次。下载源限定为本仓库的正式版。更新前检查文件大小、GitHub 公布的 SHA-256 和程序返回的版本。
- 程序会等到电脑连续空闲两分钟，避开全屏、媒体播放、尚未保存的更改以及内置工具正在运行的时段。请保留原程序所在目录的写权限。新版本启动失败时会尝试恢复备份，避免自动反复安装失败版本。
- [双上游同步说明](maintenance/README.md)记录两个项目各自的同步基线。源码同步和发布分开，普通同步不会推送客户端更新。发布需更新版本、更新日志和 `release/version.txt`，通过 Windows 测试、程序版本检查与压缩包校验后再上线。已发布的同名版本不会被覆盖。

## 原理和验证范围

程序保持 Explorer 运行，识别真正属于 explorer.exe 的主屏和副屏任务栏，记录原状态，启用自动隐藏以释放空间。接管期间还对任务栏设置空窗口区域及透明度，监听显示、位置、状态和显示器变化，必要时重新应用。已有复杂区域会保留，使用透明度等后备措施。对属于同一 Explorer 任务栏的开始按钮、XAML 呈现区域单独隐藏并记录恢复标志，在任务视图开关和桌面切换后补查。任务视图由 Smooth 绘制，切换、增加和关闭桌面仍由 Windows 执行。启动时不会改写 Winlogon Shell、设置系统任务管理器重定向或结束 Explorer。

正式版由 GitHub Actions 在 Windows x64 上用 MSVC 构建。自动测试覆盖键盘逻辑、任务栏保护、虚拟桌面数据、更新与恢复等。Windows 11 实机的触底显示、Explorer 重启、任务视图、多显示器和退出恢复仍需验证。其他任务栏美化程序可能与窗口区域或透明度冲突。

可选诊断用 PowerShell 运行 `./qa/TaskbarCheck.ps1 -Seconds 30`，同时手动触底、打开任务视图并切换桌面。退出后运行 `./qa/TaskbarCheck.ps1 -Mode Restored -Seconds 5`。脚本只读，不模拟按键、不上传数据。Active 模式下查看是否仍有原生栏可见且可点击，Restored 模式检查自用版标记是否移除。窗口自身 Visible 为真时仍可能没有任何可见区域。抽样结果无法代替肉眼检查短暂闪现。

## 编译与来源

Windows 上需 Rust stable、Visual Studio C++ Build Tools 和 Windows SDK。MSVC 构建的加载器静态链接。可直接在源码根目录运行以下命令。

```powershell
$env:RUSTFLAGS = "-Ctarget-feature=+crt-static"
cargo build --release --locked -p smooth-shell
Copy-Item target\release\smooth-desktop.exe SmoothDesktopPersonal.exe
cargo test --locked -p smooth-core -p smooth-motion -p smooth-shapes
cargo test --locked -p smooth-platform --lib keys::tests
cargo test --locked -p smooth-platform --lib taskbar::tests::edge_guard
cargo test --locked -p smooth-platform --lib taskbar::tests::the_guard_can_recover
cargo test --locked -p smooth-platform --lib taskbar::tests::no_ownership
cargo test --locked -p smooth-shell --bin smooth-desktop views::find::tests
```

也可在 Linux 上使用 Rust stable 的 `x86_64-pc-windows-gnu` 目标与 MinGW-w64 交叉编译，命令为 `cargo build --locked --release --target x86_64-pc-windows-gnu -p smooth-shell`。交叉编译需配置对应链接器及 windres。区分大小写的主机可在链接器搜索目录为 SDK 导入库 WebView2Loader.dll.lib 提供 libWebView2Loader.dll.a 别名。将输出改名为 SmoothDesktopPersonal.exe，GNU 包需要将锁定依赖 webview2-com-sys 的 x64/WebView2Loader.dll 放在可执行文件旁。

- 基于 [laroping/smooth-desktop 1.0.5](https://github.com/laroping/smooth-desktop/tree/9b5fa6a324064f4b096a4f945b89af17038768d1)，上游整合审查至 [Smooth Desktop 1.0.13](https://github.com/laroping/smooth-desktop/tree/efadc1f2482797221ba54bb15980132a3586c8c4)，修改日期 2027-01-02。
- 桌面栏及核心同步到 [fursonek/smooth 0.7.2](https://github.com/fursonek/smooth/tree/ab01cff09f4b0603bb0640538bc5282001fb2d7b)，保留 WinRust 工具集成和自用改动。项目沿用 [GPL 3.0](LICENSE)。
- 文件管理器、任务管理器及共用模块源自 [WinRust](https://github.com/HuhDept/WinRust)，© 2026 Lemxy，修改后继续保留 [MIT 和 Apache-2.0 许可](licenses/winrust/)。
- WebView2Loader.dll 为 Microsoft WebView2 SDK 的 x64 加载器。网页和 PDF 预览还需系统中的 WebView2 Runtime。
- `docs/history` 仅保存原项目说明与历史记录。自用版采用 Windows 原生桌面和右键菜单，截图可选 Windows 截图工具或内置 Smooth 截图，不提供原版永久模式及提权热键助手。
