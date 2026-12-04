<p align="center">
  <img src="assets/banner.svg" alt="Rust Cop：用 Rust 和 Bevy 编写的轨道光枪射击游戏。BlackFlagBytes 的公开测试版。" width="820">
</p>

<h3 align="center">六发子弹，三只油桶，还有一辆把每颗子弹都记在心上的车。</h3>

<p align="center">
  一款致敬 Virtua Cop 2 的轨道光枪射击游戏，由独立游戏工作室 BlackFlagBytes 用 Rust 和 Bevy 打造。
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT 许可证"></a>
  <img src="https://img.shields.io/badge/rust-edition%202021-orange.svg" alt="Rust 2021 版">
  <img src="https://img.shields.io/badge/bevy-0.16-232326.svg" alt="Bevy 0.16">
  <img src="https://img.shields.io/badge/platform-Windows-lightgrey.svg" alt="Windows">
  <img src="https://img.shields.io/badge/status-open%20beta-orange.svg" alt="状态：公开测试版">
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.tr.md">Türkçe</a> · <b>简体中文</b>
</p>

---

<p align="center">
  <img src="assets/screens/gameplay.gif" alt="第 1 区：敌人现身，一只油桶把其中两个炸飞，分数在警示条纹 HUD 里往上跳。第 5 区：蓝色轿车开始冒烟，左轮正在换弹，接着汽车起火" width="760">
</p>

## 为什么值得一看？

- **打哪儿坏哪儿的汽车。** 车窗、车灯、轮胎、后视镜和车门各自损坏，接着冒烟、起火，最后连同躲在后面的人一起炸上天。
- **喜欢热闹的油桶。** 一共三只，围在旁边的敌人越多，得分越高。
- **一个能打通整关的测试机器人。** 它和你走同一条代码路径瞄准射击，并记下每一帧。最近一次：58.8 秒通关，37 发全中，平均约 238 FPS。
- **一款认真用 Rust 做的游戏。** 工作室在持续开发，过程公开透明；下文还会正面回答“该不该用 Rust 做游戏？”。

## 开始游戏

**下载：** 在 [Releases 页面](https://github.com/hytztrk-ux/rust-cop/releases) 下载 **Rust Cop 0.1.0 Open Beta**（`v0.1.0-beta.1`，标记为预发布）的 Windows 压缩包，解压后运行 `rust_cop.exe`。

**或者自己编译**（使用稳定版 Rust）：

```sh
git clone https://github.com/hytztrk-ux/rust-cop
cd rust-cop
cargo run --release
```

首次编译需要连同 Bevy 一起编译，会花几分钟。游戏从 `assets/` 读取文件，请在仓库根目录运行。这是测试版：只有一关，仅在 Windows 上测试过。

| 操作 | 输入 |
|---|---|
| 瞄准 | 鼠标 |
| 射击 | 鼠标左键 |
| 换弹 | 鼠标右键、`R`，或朝屏幕边缘开枪（空枪只会咔哒一声，不会自动换弹） |
| 暂停 | `Esc` |
| 结算 / 游戏结束后继续 | 鼠标左键 |

## 0.1.0-beta.1 有什么新内容

- **一辆全新的车。** 第 5 区的轿车现在会一步步散架：引擎盖、后备箱、车门、保险杠、轮胎和车顶，最后只剩一具烧焦的残骸。
- **有衣柜的角色。** 彩色衣服、五官和配饰。平民戴着安全帽、穿着反光背心，或者戴着帽子、背着包，“别打那个人”从此容易多了。
- **换弹现在是你的事。** 空枪只会可怜地咔哒一声。用鼠标右键、`R` 或朝屏幕边缘开一枪来换弹。
- **焕然一新的外观。** HUD、标题、暂停和设置画面换上了警示条纹和铁锈橙边框，弹药用子弹壳表示，生命用警徽表示。

## 截图

<p align="center">
  <img src="assets/screens/title.png" alt="标题画面：警徽标志、铁锈橙和黄色的 RUST COP 字样、警示条纹" width="49%">
  <img src="assets/screens/hud.png" alt="游戏内 HUD：分数、区域计数、警徽生命和六发子弹" width="49%">
</p>

<p align="center">
  <img src="assets/screens/characters_closeup.png" alt="特写：戴帽子背包的平民，旁边是戴礼帽和墨镜的敌人" width="49%">
  <img src="assets/screens/characters_civilian.png" alt="戴安全帽、穿反光背心、举起双手的平民，身处油桶旁的敌人之间" width="49%">
</p>

<p align="center">
  <img src="assets/screens/car.png" alt="第 5 区的轿车，还完好无损" width="49%">
  <img src="assets/screens/car_damaged.png" alt="同一辆轿车，几枪之后：冒着烟，部件被打飞，左轮正在换弹" width="49%">
</p>

---

<details>
<summary><b>测试版包含什么</b></summary>
<br>

Rust Cop 以世嘉的《Virtua Cop 2》为参照和灵感来源：游戏带着你沿固定路线前进，在每个区域停下，你要在持枪歹徒开枪之前击倒他们，同时不能误伤混在其中的平民。本作是粉丝自制的致敬作品。所有代码均为原创，未使用世嘉游戏中的任何内容；本项目与世嘉无关，也未获得世嘉认可。

- **五个区域，一个港口关卡。** 镜头沿轨道穿过平面着色的低多边形港口，区域内敌人全部倒下后继续前进。
- **六发左轮。** 换弹需要一点时间，而且得你自己来：空枪扣扳机只会咔哒一声。
- **命中部位。** 头部、身体、四肢和手中的枪分别判定。爆头 500 分；身体或四肢 100 到 400 分，开枪越早分越高。
- **Justice Shot。** 把敌人手里的枪打掉，得 1,000 分，外加问心无愧。
- **平民。** 误伤一名平民扣 500 分并失去一条命。
- **可见性规则。** 你看不见的敌人无法开枪。躲在掩体后的敌人必须先现身才构成威胁。
- **爆炸油桶。** 一共三只，爆炸半径 3 米。每波及一名敌人得 1,000 分，第一名之后每多一名再加 1,500 分，所以一次炸到两名是 3,500 分。爆炸范围内的平民按误伤平民计算。
- **第 5 区的汽车。** 敌人拿它当掩体，你拿它当靶子。车窗一枪就碎，车灯熄灭，被打中的轮胎让那一角塌下去，后视镜掉落，引擎盖、后备箱和车门先凹陷，再脱落并在地上弹跳。挨够了子弹，车会先冒烟、再起火，下一枪就把它引爆，计分方式与油桶相同。敌人的子弹也会打碎车窗。
- **标题画面、暂停和结算。** 在标题画面开始游戏、进入设置或退出；`Esc` 暂停游戏。结算画面会按命中率、Justice Shot 次数和剩余生命加分。
- **游戏内设置。** 鼠标灵敏度、主音量、准星大小、窗口模式、FPS 上限和屏幕震动。
- **设置会保存。** 修改写入游戏运行目录下的 `settings.cfg`，下次启动时读取。

游戏内 HUD 为英文；菜单目前为土耳其语。

</details>

<details>
<summary><b>它是怎么搭起来的</b></summary>
<br>

```mermaid
flowchart LR
    IN[鼠标或测试机器人] --> MN[menu<br/>标题、暂停、瞄准]
    ST[settings<br/>settings.cfg] --> MN
    MN --> W[weapon<br/>射击、换弹、命中部位]
    L[level<br/>五个停靠点、敌人出场] --> WD[world + characters<br/>搭建场景]
    WD --> R[rail<br/>停靠点之间的镜头]
    R --> E[enemy<br/>敌人 AI]
    V[visibility<br/>视线判定] --> E
    W --> BC[barrel + car<br/>爆炸、可破坏部件]
    W --> S[state<br/>分数、弹药、生命]
    BC --> S
    E --> S
    W --> FX[fx + audio]
    S --> H[hud]
```

游戏由 `src/` 下约二十个模块组成，Rust 代码略多于 6,000 行。每个模块包含几个作用于共享组件和资源的 Bevy 系统，因此可见性规则、命中部位、汽车和测试机器人都是一小段代码，彼此知之甚少。`config` 存放常量和帧率上限，`textures` 生成贴图，`prelude` 让各模块互相可见。

游戏中的模型都用代码构建：港口、场景道具、油桶、汽车和你手里的枪，都是启动时由代码拼装出来的网格。角色使用 [Quaternius](https://quaternius.com) 的 CC0 人体模型和动画套件。

有两个决定来自测试。窗口使用 Mailbox 呈现模式并限制在 240 FPS，因为默认的垂直同步模式在 60 Hz 外接显示器上会明显卡顿。另外，`Cargo.toml` 即使在 debug 构建中也以完整优化编译依赖项，这样 Bevy 跑得快，游戏自身的代码依然编译得快。

</details>

<details>
<summary><b>测试机器人和实测数据</b></summary>
<br>

`RUSTCOP_BOT=1` 会用一个机器人替代鼠标，它和玩家走同一条代码路径来瞄准、射击和换弹。它会打完整个关卡，把结果、分数、命中率和帧时间写入 `test_log.txt`，然后关闭游戏。机器人运行时静音，并且不读写你保存的设置。

```powershell
$env:RUSTCOP_BOT = "1"; cargo run --release
```

最近一次运行，release 构建：

| | |
|---|---|
| 结果 | 58.8 秒通关 |
| 分数 | 42,000 |
| 命中 | 37 发全部命中 |
| 帧率 | 平均约 238 FPS，上限 240 FPS，没有超过 33 毫秒的帧 |
| 硬件 | NVIDIA GeForce RTX 4050 Laptop GPU，Vulkan，Windows 11 |

环境变量（均为可选）：

| 变量 | 作用 |
|---|---|
| `RUSTCOP_BOT=1` | 测试机器人打完关卡并写入 `test_log.txt` |
| `RUSTCOP_MUTE` | 任意值即静音 |
| `RUSTCOP_VOLUME` | 主音量 `0`–`100`，优先于上面两项 |
| `RUSTCOP_FPS_CAP` | 帧率上限，默认 `240`，`0` 为不限；优先于设置中的值 |
| `RUSTCOP_PRESENT` | 呈现模式：`mailbox`（默认）、`fifo`、`immediate`、`relaxed`、`auto` |
| `RUSTCOP_NOVSYNC=1` | 关闭垂直同步和帧率上限，用于测量 |

</details>

<details>
<summary><b>该不该用 Rust 做游戏？</b></summary>
<br>

这个项目存在的理由之一就是回答这个问题，以下是目前的答案。

**行得通的地方。** Bevy 的 ECS 让各个功能互不纠缠。可见性规则、命中部位、油桶、汽车和测试机器人，都成了几个独立的系统，而不是散落在同一个游戏循环里的改动。最初那个 4,000 行的单文件被一次性拆成多个模块时，编译器把每一处断开的引用都指了出来，拆完后游戏的表现和之前完全一样。性能至今不需要任何调优：笔记本显卡上平均约 238 FPS。`cargo build` 产出一个无需安装运行时的单一可执行文件。而且整个游戏都是代码，自动化的机器人测试也就顺理成章。

**行不通的地方。** 没有编辑器。关卡里每个位置都是源文件中的一个数字，每次目测检查都意味着重新编译；久而久之，心算米数的功夫会突飞猛进。编译时间会左右你的工作方式，所以清单文件单独优化依赖项。Bevy 的 API 在版本之间仍在变化，教程和答案很快过时，现成的答案总体也偏少。和 Unity、Unreal 或 Godot 相比，美术、动画和音频的工具链还很单薄。

**结论。** 如果是以代码驱动、美术简洁的游戏，是想学 Rust，或者是习惯用代码思考的小团队：可以，而且乐在其中。如果是内容繁重、团队里有美术和策划的游戏，或者有硬性截止日期的项目，带编辑器的引擎仍然是更务实的选择。随着游戏的成长，我们会继续更新这个答案。

</details>

<details>
<summary><b>局限</b></summary>
<br>

- **只有一关。** 五个区域的港口；测试机器人不到一分钟就能通关。
- **五官要凑近看。** 眼睛和眉毛只有近距离才看得清；隔着半个港口，一张脸只有几个像素。
- **就测试而言仅限 Windows。** Bevy 支持 Linux 和 macOS，但还没有人在那里试过这款游戏。
- **菜单只有土耳其语。** HUD 是英文。
- **只支持鼠标。** 不支持手柄和光枪。
- **残骸不会复原。** 重新开始后油桶和汽车不会恢复，需要重启游戏。

</details>

<details>
<summary><b>路线图</b></summary>
<br>

已计划、尚未完成：

- 更流畅的角色动画：侧移，以及向上和向下瞄准
- 菜单语言选项，先做英文
- 连击计分
- 更多敌人类型和更多关卡
- 在 Linux 和 macOS 上测试
- 在 Releases 页面定期发布测试版

</details>

---

欢迎用英文或土耳其语提交 issue 和 pull request。Rust Cop 以 [MIT](LICENSE) 许可证发布。

<p align="center"><sub>出品：<a href="https://www.blackflagbytes.com">BlackFlagBytes</a>，一家挂着黑旗的小型独立游戏工作室。</sub></p>
