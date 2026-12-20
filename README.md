# 时光相册

Android 应用和两个 Windows 客户端共享本地 Python 服务。桌面版用 Qt WebEngine 加载网页，原生版用 Rust 和 egui 绘制界面，常用视频优先通过 Windows 播放，兼容播放使用 Qt。两版使用同一份原件、人物分组和索引。

## 看照片与找照片

- 在手机大图上向上滑动，或点右上角的信息按钮，可查看文件信息、同日照片和所在相册。向下拖动卡片顶部即可收起。沿底部胶片栏滑动可快速选片。
- 手机「照片 → 筛选」提供个人收藏、仅照片、视频、截屏。开启「主图库隐藏截屏」只改变首页，截屏仍能从筛选入口查看。识别依据为常见目录和文件名前缀。
- 在查看器里点爱心或多选后批量收藏。手机爱心由本机保存，手机的释放空间和跨设备删除核对会跳过收藏的项目。取消收藏不会取消手动保留。两个电脑客户端共用电脑本地的个人收藏记录，电脑与手机的爱心分别保存。电脑收藏不影响移动或删除操作。
- 电脑看照片时按 F 可切换收藏。多选至少两张照片后，点「并排比较」或按 C。滚轮与双击控制两图的缩放，拖动可同步查看细节。选择多张时，左右键只更换右图，可交换左右，按 1 或 2 分别切换收藏。按 0 还原缩放，Esc 退出。比较使用长边最多 3072 像素的临时预览，视频不参与。

- 在手机同一张照片的缩略图上双指张开可看大图。跨缩略图捏合或张开可调整列数。在大图上单击隐藏工具栏，双击放大，双指可随焦点缩放。轻微缩小后松手会回弹，继续捏合或向下拖动可回到当前照片所在的位置。
- 搜索可输入「今天」「昨天」「往年今日」或「2025年10月18日」，也能加上地点或相册名，用空格分隔。往年今日只保留过去同月同日的记录。
- 在电脑原生版、Qt 版和手机的照片详情里点「查找相似照片」。它使用电脑已有的画面索引，最多列出 60 张其他照片。手机第一次查某张照片需连接已配对的电脑。断开后，有效缓存仍可用，已变更的预览会被过滤掉。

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

## 隔离回归测试

使用 Windows 和 Python 3.11，在已安装 Pillow、numpy、cryptography 和 psutil 的环境中运行。视频用例使用 imageio-ffmpeg，未安装时明确跳过。测试仅用临时文件。没有 pillow-heif 时测试引导只替代解码器注册，RAW 解码按需导入。未验证这些格式的实际解码。正常运行仍需完整依赖。

```powershell
Set-Location .\本地相册
python -m unittest -v test_search_precision test_import_checks test_versions test_thumbnails test_visual_worker test_people_isolation
python test_cross_review.py
```

人物验证推荐运行 test_people_isolation.py，自动在临时目录创建合成向量与索引。手动运行 验证人物.py 必须设置 ALBUM_DATA 为相册之外独立的模拟目录，内含 索引.json 与 人物/faces.sqlite。--sample、--serve 还要求显式设置 ALBUM_ROOT 为独立的模拟媒体目录。不要在正式启动环境持久化这些变量。

## 本地依赖与隐私

- 源码包含两个 PC 客户端、安卓客户端、本地服务及电脑端手机连接模块。未包含手机安装包、第三方运行时、用户媒体、缩略图、数据库、配对信息、签名密钥或备份清单。
- 模型及地理数据需要单独配置。在「本地相册/数据」下，画面搜索使用「画面搜索/model.onnx」和「画面搜索/tokenizer.json」，人物使用「人物/yunet.onnx」和「人物/sface.onnx」，地点使用「地点/world.json」与「地点/地区.zip」。缺少资源会影响相应功能。
- 数据线同步需已授权的 Android 设备和匹配的手机端。用环境变量 ALBUM_DEVICE 指定设备序列号，ALBUM_ADB 指定 adb.exe 路径。仓库版使用「手机/导入」作为导入目录。
- U 盘备份默认未配置，需在本机设置 ALBUM_BACKUP_VOLUME 并准备匹配的备份编号和清单。请勿将任何设备身份数据或本地资料加入版本控制。
- 本仓库默认忽略未列入源码范围的文件。添加新资源前需检查内容及忽略规则。

## Android 客户端

源码位于「本地相册/手机端」，包括 Manifest、Java 源文件、图标、亮暗主题和七组逻辑测试。支持 Android 8.0 及以上版本。构建脚本针对 Windows，无需 Gradle。

1. 先安装根目录 requirements.txt 中的 Python 依赖。将 ALBUM_JAVA 或 JAVA_HOME 指向 JDK 11 根目录。
2. 将 ALBUM_ANDROID_TOOLS 指向本机的构建工具目录。该目录下需要 platform.jar（Android API 33 的 android.jar），以及 android-13 子目录，内含 aapt2.exe、zipalign.exe、core-lambda-stubs.jar、lib/d8.jar、lib/apksigner.jar 和配套依赖。未设置时默认使用手机端下的 tools。
3. 在仓库根目录执行 `python 本地相册/手机端/build.py`。脚本会在本机生成证书指纹代码、签名并校验 APK，结果位于手机端下的「发布」目录。

首次构建会在当前用户的 LOCALAPPDATA 下的 ShiguangAlbum 目录中生成本机身份和安卓签名材料。请在提供相册服务的电脑上构建。保管好原签名和密码，更新已安装的应用需要沿用原签名。不要将这些文件、生成的 Pin.java、预览包、安装包或设备记录提交到仓库。

在「本地相册/手机端」中执行以下命令可以独立测试批量选择、翻页、缩放、搜索、外观与预览版本。

```powershell
New-Item -ItemType Directory -Force build
$cases = 'KeepSelection','PageMotion','PhotoMotion','AlbumQuery','Appearance','VersionKey','PhotoFilter'
$sources = foreach ($case in $cases) { "src/$case.java"; "$($case)Test.java" }
javac -encoding UTF-8 -d build $sources
foreach ($case in $cases) { java -cp build "org.shiguang.album.$($case)Test" }
```

## 桌面操作

- 全部照片按日期分组，右侧可跳转。左栏可折叠。在「我的相册」按 Ctrl 滚轮可独立调整封面大小。
- 鼠标侧键沿浏览历史后退或前进。打开大图后连续翻页只占一条记录。
- 画面搜索沿用照片向量。输入「四人合照」等明确人数时，优先展示相似且已有检测人数相符的照片。未建立人物索引时仍可搜索。
- 在 Windows 任务计划程序中可选配置登录时及每小时运行 Python，参数为 `-I -S "本地相册目录的绝对路径\trash_cleanup.py"`。该任务会永久清理应用回收站中已满 30 天并通过校验的文件。克隆源码不会自动注册任务。

### 多选和跨设备删除记录

右键或 Ctrl 加左键选中照片、视频或相册。进入选择模式后可继续左键勾选，再点取消。选相册会选中当前筛选范围内的媒体文件，不删除目录。

通过电脑相册移入回收站时，本机记录文件内容的 SHA-256。恢复时解除对应记录，过期清理后仍保留指纹。同内容的其他副本也会跳过，重新编码后的文件会视作新文件。资源管理器直接删除无法追踪。

一键同步只跳过内容匹配的手机文件，并在本地生成 数据/手机导入/已删除待核对.json。U 盘仅比对历史记录，不能据此认定备份仍在。两边均不自动删除。备用 MTP 导入通过 ALBUM_MTP_NAME 指定设备名称。

### 连选和跨设备核对

在 Windows 客户端右键或 Ctrl 点选起点，Shift 点终点选中连续一段。Ctrl + Shift 点终点追加范围，按当前显示顺序生效。可对照片、视频和相册封面使用。

电脑「相册管理 → 跨设备删除同步」提供两条独立流程，常规导入仍然不删除设备内容。

- 手机需 USB、已配对的 Android 1.9.0 或更新版本和媒体读取授权。长按候选预览，手动勾选后复核原件并交由系统确认移入手机回收站。跳过保留、收藏、受保护类别及无法确认的项目。手机有保留项与候选文件大小相同时也会保守跳过。
- U 盘需接入已登记的备份盘。核对备份记录中的路径和内容后，仅在明确勾选并二次确认后永久删除。手机保留设置不适用于独立的 U 盘操作。核对结果五分钟内有效。仅在电脑回收站尚有记录和缓存时提供缩略图。
- 可运行 python test_cross_review.py 在临时目录验证 U 盘保护逻辑。
