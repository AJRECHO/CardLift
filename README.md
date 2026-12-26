<p align="center">
  <img src="assets/logo.png" width="120" alt="CardLift logo">
</p>

<h1 align="center">CardLift</h1>

<p align="center">
  <b>无需越狱的 Windows Apple Wallet 卡面提取工具（支持 iOS 18+）</b><br>
  <sub>Rust 原生轻量客户端 · 基于 <code>airlift</code> AirTraffic 同步通道</sub>
</p>

<p align="center">
  <b>简体中文</b> · <a href="README.en.md">English</a>
</p>

---

## 系统兼容性

| iOS 版本 | 支持状态 | 说明 |
| :--- | :--- | :--- |
| **iOS 18.0 – 27.0.1** | ✅ 支持 | 完整支持钱包卡片扫描与高清卡面提取 |
| **iOS 27.2 beta 1 – beta 2** | ✅ 支持 | 正常可用 |
| **iOS 27.2 beta 3+** | ❌ 已修复 | Apple 在 beta 3 修补了底层 `airlift` AirTraffic 通道，无法提取 |

> [!IMPORTANT]
> 如果你需要继续使用 CardLift，请**不要升级到 iOS 27.2 beta 3 及更高版本**。Apple 已在 beta 3 中修补了底层 AirTraffic 同步通道。

---

## 主要特性

- 🖼️ **高清卡面导出**：支持将 Apple Wallet 卡片卡面导出为 **PNG**（自动读取最高分辨率）、**JPG**（质量 92）或 **PDF**。
- 📡 **实时扫描卡片**：点击「开始扫描」后在 iPhone 钱包中点按卡片，通过 `syslog_relay` 实时捕获并自动填入卡片 Hash。
- 📝 **已扫描列表与备注**：自动保存已扫描卡片与自定义备注（`%LOCALAPPDATA%\CardLift\cards.json`），方便后续在下拉框里直接识别与回选。
- 📁 **一键保存路径与格式切换**：默认保存到系统 `Downloads`（下载）文件夹，支持 **PNG / JPG / PDF** 快捷切换（清空路径即可恢复每次弹窗选择）。
- 📶 **支持 USB 与 Wi-Fi 连接**：可通过 USB 数据线或已配对的局域网 Wi-Fi 进行扫描和提取。
- 🎨 **浅色 / 深色 / 跟随系统主题**：默认蓝白浅色界面，支持一键切换深海夜蓝深色模式或自动跟随 Windows 系统主题与标题栏配色。
- 🌐 **中英双语界面**：首次启动默认简体中文，顶栏随时可切换 English 并记住选择。
- ⚡ **原生轻量单文件**：基于 Rust + `egui` 构建，单个 `CardLift.exe`（约 7 MB），无需 Python、WebView 或额外运行库。
- 🔄 **断连可恢复**：内置 Books 状态快照与恢复日志，读取完成后自动将原卡面写回原位。

---

## 运行要求

- **Windows 10 / 11（64 位）**
- **Apple Mobile Device Support / 64 位 iTunes**（用于与 iPhone 建立通信）
- 首次信任与配对需要一根 **Lightning 或 USB-C 数据线**
- 使用 **Wi-Fi 模式**需开启 Wi-Fi 同步，并保持电脑与 iPhone 处于**同一局域网**

---

## 安装与使用

### 直接运行预编译版
1. 前往 [Releases](https://github.com/AJRECHO/CardLift/releases) 下载 **`CardLift.exe`**。
2. 通过 USB 连接 iPhone，解锁手机，如弹出提示请点击**「信任此电脑」**。
3. 双击运行 **`CardLift.exe`**。开启 Wi-Fi 同步后，后续使用可脱离数据线。

---

## Wi-Fi 连接设置

1. 首次配对先通过 **USB** 将 iPhone 连接到电脑。
2. 在 **Apple 设备（Apple Devices）** 或 **iTunes** 中，勾选**「通过 Wi-Fi 与此 iPhone 同步」**（Show this iPhone when on Wi-Fi / Sync with this iPhone over Wi-Fi）。
3. 点击应用保存设置，并保持电脑与 iPhone 处于**同一局域网**下。
4. 回到 CardLift 点击**「刷新」**，确认设备列表已显示 **WiFi** 连接方式。
5. 拔掉数据线，再次点击**「刷新」**，并将连接方式选为**「WiFi」**（仅 WiFi）。如希望自动切换，可保持**「自动」**（优先 USB）。

> [!NOTE]
> 当 USB 与 Wi-Fi 同时可用时，**自动**模式会优先走 USB，不可用时回退到 Wi-Fi。如需确保全程走 Wi-Fi 通道，请先拔掉 USB 数据线、点击**「刷新」**后再选择**「仅 WiFi」**——因为 Apple 的 AirTraffic API 按设备 UDID 自动选路，不接受手动指定传输方式。

---

## 提取卡面步骤

1. 通过 **USB** 或已配对的 **Wi-Fi** 连接 iPhone，并保持手机**处于解锁状态**。
2. 先点击**「开始扫描」**，再打开 iPhone **钱包**，点按要提取的卡片即可扫描到并自动填入 Hash（也可直接粘贴 Hash，或给卡片添加备注并点击「保存备注」）。
3. 确认**「保存路径」**（默认系统下载目录）并选择导出格式（**PNG / JPG / PDF**）。
4. 点击**「提取卡面照片」**，提取期间保持 iPhone 连接并解锁（通常需要 10–30 秒），右侧**「提取进度」**会实时显示当前步骤。
5. 完成后可在右侧直接预览卡面，或点击**「打开文件」** / **「在文件夹中显示」**。

> [!NOTE]
> **读取机制与断连恢复说明**：由于 AFC 无法直接访问受保护的钱包卡面目录，CardLift 会通过 Books / AirTraffic 同步将目标卡面临时搬运到 `/var/mobile/Media`，经 AFC 读取字节后再写回原目录、恢复 Books 快照并清理临时副本。  
> 如果中途意外断开连接，请**保持 iPhone 连接并再次点击「提取卡面照片」**——程序会先读取恢复日志（`%LOCALAPPDATA%\CardLift\pending-card-reads`）自动把原文件还原。请勿手动删除 `/var/mobile/Media/airlift-recovered-*` 或恢复日志。

---

## ⚠️ 故障排查与驱动修复（连不上 / 同步卡住时）

> [!TIP]
> **识别不到 iPhone、AirTraffic 同步一直卡住，或提取失败？**  
> Windows 上最常见的原因是 Apple USB 驱动损坏或冲突，按以下 5 步即可快速修复：
> 1. 下载并安装 **[爱思助手 / 3uTools](https://www.3u.com/)**。
> 2. **先拔掉电脑上的 iPhone**。
> 3. 在工具里打开 **工具箱（Toolbox） ➔ 修复驱动（Repair Driver）**。
> 4. 点击 **立即修复（Repair Now）**，等待 Apple 驱动重新安装完成。
> 5. 重新插上已解锁的 iPhone，点击**「信任」**，然后重新打开 **CardLift**。

其他常见提示：
- **扫描没反应**：确认右上角状态胶囊为绿色**「就绪」**，保持 iPhone 解锁，并在钱包里实际点开卡片详情。
- **提示设备无 PNG 卡面**：该卡片仅内置 PDF 资源，将格式切换为 **PDF** 重试即可。
- **提示设备无 PDF 卡面**：该卡片仅内置 PNG 资源，将格式切换为 **PNG** 或 **JPG** 重试即可。
- **PDF 无法预览**：应用内暂不渲染 PDF，点击**「打开文件」**用系统默认程序查看即可。

---

## 从源码构建

前置环境：[Rust 工具链](https://rustup.rs/)（stable）。

```powershell
git clone https://github.com/AJRECHO/CardLift.git
cd CardLift

cargo test
cargo build --release
```

编译产物位于 `target\release\CardLift.exe`（`build.rs` 会自动嵌入 `assets/cardlift.ico` 文件图标）。

重新生成 Logo 与图标（需要 Python Pillow）：

```powershell
python assets/generate_logo.py
```

---

## 致谢与许可证

本项目采用 **MIT 许可证** 开源，详见 [`LICENSE`](LICENSE) 与 [`CREDITS.md`](CREDITS.md)。

- **[@Lumid-Off](https://github.com/Lumid-Off)** — [AirCard-Windows](https://github.com/Lumid-Off/AirCard-Windows)（MIT），本项目改编了其 Apple 设备通信、AirTraffic/Airlift 通道与 syslog 卡片扫描底座。
- **[@mak5er](https://github.com/mak5er)** — 原版 macOS AirCard 与相关研究。
- **[0xjohnny (@0xjohnnydev)](https://github.com/0xjohnnydev)** — [AirLift](https://github.com/0xjohnnydev/airlift) AirTraffic / ATAirlock 同步通道研究。

本项目与 Apple Inc. 无任何关联，请仅用于个人自有设备。
