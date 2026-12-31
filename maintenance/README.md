# 同步两个上游

使用 Python 3.10+、Git 2.35+ 和完整的自用版克隆。在项目根目录执行命令。脚本不会提交、推送、创建标签或发布安装包。

`maintenance/upstreams.json` 记录两次独立集成的基线。首次基线为 Smooth 0.7.1 和 Smooth Desktop 1.0.5。每次都用同一个上游的旧快照、新快照和自用版当前内容做三方合并，避免把两个不同版本的桌面栏直接叠加。

## 检查

同步任务栏相关改动时保留自用版的底板、拖放顺序、开始菜单归属和文字排版。发布前检查以下场景。

- 普通窗口最大化后底板应覆盖整个预留区。全屏视频、退出全屏、自动隐藏和多屏切换应同步收放整条任务栏。
- 跨区拖动胶囊，Shift 拖动图标，再单独排列固定和未固定应用。取消不能写入新顺序，正常松手后重启应恢复顺序。
- 把 Win 键设置为居中打开。将独立徽标胶囊分别拖至左、中、右区，在各屏幕点击。确认菜单从该徽标展开并收回，整个过程中已打开的应用、状态和通用胶囊都留在原位，原来自定义的应用顺序不变。缩放应用图标时不能放大开始菜单。
- 在 100%、125%、150% 缩放下对照“中”“英”、网络图标和双行时间日期。检查深浅色和输入法提示框。Windows 构建的 bar-samples 仅用于静态对照，仍需在实际桌面检查动画、输入和工作区。

```sh
python maintenance/sync.py check
python maintenance/sync.py check --offline --json
```

第一条命令获取 [Smooth](https://github.com/fursonek/smooth) 和 [Smooth Desktop](https://github.com/laroping/smooth-desktop) 默认分支的 HEAD。只写入本地 `refs/smooth-personal/upstream/`，不会改变当前分支或工作区。第二条复用本地快照。若两组 base 都等于 target，无需同步。若历史被改写或缺少基线对象，工具会中止，请核对上游和本地历史。

| 标记 | 处理 |
|---|---|
| owned | 自用版与上游旧快照一致，暂存对应的源码更新 |
| three-way | 双方改过的普通源文件，先用临时索引尝试三方合并 |
| personal | 手动移植任务栏、Explorer、快捷键、更新器、工具联动等定制逻辑，保留自用版行为 |
| overlap | Smooth Desktop 中也改动了 Smooth 负责的六个模块，逐项移植独有功能，排除已同步的重复补丁 |
| manual | 检查依赖、构建脚本、许可证、资源、文档和新增模块。不会自动引入任何工作流或发行配置 |
| present | 当前内容已等于上游新快照 |

## 集成

一次只处理一个来源。在干净的集成分支操作。若两个来源同时更新，先处理 Smooth 六个核心模块，提交并测试后再处理 Desktop 的 common、files、picker、tasks 和独有功能。以下示例中的 SHA 替换为检查输出对应的完整 target。

```sh
git switch -c sync/smooth-next
python maintenance/sync.py stage smooth SHA
git diff --cached
```

审查比较链接和所有手动项，特别留意上游新增的依赖和构建脚本。三方预检冲突时正常工作区保持原样。可用 `git diff BASE SHA -- 路径` 逐项处理，确认后用 `git add` 暂存。不要覆盖个人版的仓库地址、版本、工作流或更新渠道。保留 Smooth 绘制的 Win+Tab 任务视图、原生虚拟桌面、开始按钮及任务栏屏蔽和退出恢复。排除永久替换系统外壳的改动。

验证核心逻辑及受影响的 Windows 代码，按项目 README 和 CI 执行测试。确认后记录进度。

```sh
python maintenance/sync.py record smooth SHA --reviewed
git diff --cached --check
git diff --cached --stat
```

若某个本应合入的自动项确需保留本地版本，可在 record 时逐个传入 `--skip 路径`，提交说明中写清理由。手动项需要维护者审查，无法仅凭 Git 判断兼容性。未处理的功能或未通过的测试不得推进基线。检查暂存区，提交该来源的代码和基线。另一个来源把命令里的 `smooth` 换成 `desktop`。集成分支经 CI 验证后再合入主线。

常规同步不调整应用版本。小改动合批发布，重要功能或重大修复通过验证后单独发布。脚本的离线回归测试可独立执行。

```sh
python maintenance/test_sync.py
```

## 中国大陆放假调休数据

程序内置构建时的 [calendar/china.json](../calendar/china.json)，启用中国大陆日历且允许更新时，启动及之后每 24 小时检查自用仓库 main 的同一份文件。只下载数据。不要把调休表绑到程序版本或上游同步基线。

1. 查看已有年份与修订号。检索中国政府网及政府网站全文转载的国务院办公厅年度通知和更正，尤其留意下一年度通知。逐项核对标题、年份、文号、起止日期、跨月跨年安排和周末上班日期，保留可直接访问的政府原文。没有原文或信息矛盾时保留已核实的数据，不预测调休。
2. 使用现有 schema 1。每年一条记录，含 year、source（HTTPS 的 gov.cn 或其子域名原文）、notice 和 holidays。每个假期用 name、含首尾的 start/end 和 work 数组，日期均为 YYYY-MM-DD。合并的国庆中秋按同一假期记录。保留旧年份，只在内容变化时将 revision 增至北京时间 YYYYMMDD 与旧值加一中的较大者。
3. 在集成分支执行 `cargo test --locked -p smooth-core cn_days` 与 `cargo test --locked -p smooth-core cn_lunar`。Windows CI 的 holiday_updates 测试覆盖年度新增、损坏文件、旧版及缓存回退。复核月历里“休”“班”和原文链接，尤其检查跨月补班。必要时用[香港天文台公历与农历对照表](https://www.hko.gov.hk/tc/gts/time/conversion.htm)复核农历与节气。
4. 验证通过才快进 main，核对远端文件与本地哈希。纯数据更新无需改 release/version.txt、打标签或另发程序。出错时保留历史，在更高修订号中修正。
