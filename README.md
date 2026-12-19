# 时光相册

两个 Windows 客户端共享本地 Python 服务。桌面版用 Qt WebEngine 加载网页，原生版用 Rust 和 egui 绘制界面，视频播放仍调用 Qt。两版使用同一份原件、人物分组和索引。

## 运行

在 Windows 上安装 Python 3.11、Microsoft C++ 生成工具及 Rust MSVC 工具链。在仓库根目录用 PowerShell 执行以下命令。虚拟环境应放在相册目录之外。

```powershell
python -m pip install -r requirements.txt
$env:ALBUM_PYTHON = (Get-Command pythonw.exe).Source
python .\本地相册\桌面端\desktop.py
```

原生版可在同一环境执行以下命令。

```powershell
cargo run --release --locked --manifest-path .\本地相册\原生端\Cargo.toml
```

把照片目录放在「本地相册」旁。首次试用请使用测试资料。移动和移入回收站会操作电脑上的文件。网页和原生版共用本地端口 18764，请避免同时运行两个不同目录的服务。

## 本地依赖与隐私

- 源码快照仅包含两个 PC 客户端、服务及电脑端手机连接模块。未包含手机安装包、第三方运行时、用户媒体、缩略图、数据库、配对信息、签名密钥或备份清单。
- 模型及地理数据需要单独配置。在「本地相册/数据」下，画面搜索使用「画面搜索/model.onnx」和「画面搜索/tokenizer.json」，人物使用「人物/yunet.onnx」和「人物/sface.onnx」，地点使用「地点/world.json」与「地点/地区.zip」。缺少资源会影响相应功能。
- 数据线同步需已授权的 Android 设备和匹配的手机端。用环境变量 ALBUM_DEVICE 指定设备序列号，ALBUM_ADB 指定 adb.exe 路径。仓库版使用「手机/导入」作为导入目录。
- U 盘备份默认未配置，需在本机设置 ALBUM_BACKUP_VOLUME 并准备匹配的备份编号和清单。请勿将任何设备身份数据或本地资料加入版本控制。
- 本仓库默认忽略未列入源码范围的文件。添加新资源前需检查内容及忽略规则。
