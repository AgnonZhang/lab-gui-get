# DuckTrack

DuckTrack 用于采集桌面操作轨迹（鼠标、键盘、滚轮、拖拽）并导出结构化数据，配合 `openadapt-capture` 生成屏幕视频用于后续标注与训练。

本项目包含两部分：
- `tauri-annotator`：Tauri 2 桌面应用（Rust 命令层 + TypeScript 前端）
- `ducktrack` Python 服务：录制引擎与 FastAPI 接口（由 Tauri 前端调用）

---

## 1. 环境要求

### Python 服务端（录制与数据接口）
- Python `>= 3.11`
- 依赖安装：
  ```bash
  pip install -r requirements.txt
  ```

### Tauri 桌面端
- Node.js `>= 20`
- Rust（stable）+ Cargo
- 前端依赖安装（在 `DuckTrack/tauri-annotator`）：
  ```bash
  npm install
  ```

### 视频采集要求（必须）
- 安装 `openadapt-capture`
- 依赖安装后无需额外启动 OBS 或配置 WebSocket
- 默认会在录制目录下生成 `recording.db` 与 `oa_recording-*.mp4`
- 当前标注器会优先使用步骤截图预览；若录制元数据支持连续时间轴，则会自动启用视频对齐

## 2. 快速开始

### 2.1 运行 Tauri 版本（录制 + 标注一体化）
先安装 Python 依赖，然后启动 Tauri：
```bash
# DuckTrack/
pip install -r requirements.txt

# DuckTrack/tauri-annotator/
npm install
npm run tauri dev
```

重要：
- 开发模式（`npm run tauri dev`）会连接 `http://localhost:1420`，如果 Vite 未启动会看到 `ERR_CONNECTION_REFUSED`。
- 日常使用请运行发布版：`tauri-annotator/target/release/ducktrack-annotator.exe`。
- 不要运行 `tauri-annotator/target/debug/deps/ducktrack_annotator.exe`（这是 Cargo 中间产物）。
- 可直接双击 `start_annotator.bat` 一键启动发布版。

说明：
- 录制控制（开始/暂停/继续/停止）和标注都在同一个 Tauri 窗口内。
- Tauri 会尝试自动拉起 `DuckTrack/main.py` 后端；如果自动启动失败，可手动执行 `python main.py` 后再启动 Tauri。

### 2.2 历史构建方式（旧）
```bash
python build.py
```
生成位置：`dist/DuckTrack.exe`（旧 PyInstaller 打包路径，当前主推荐是 Tauri 版本）

---

## 3. 录制与标注流程

推荐流程：
1. 启动 DuckTrack 主程序并开始录制
2. 完成操作后停止录制（生成 recording 目录）
3. 主程序会直接切换到内置标注页并加载该录制
4. 对每步操作填写 `step_instruction`

录制目录默认在：
`Documents/DuckTrack_Recordings`

---

## 4. 当前导出行为（已调整）

### 4.1 视频输出
- 由 `openadapt-capture` 输出 `oa_recording-*.mp4`
- 同目录保留 `recording.db`，用于保留原始捕获结果
- 由于该视频为 action-gated video，标注器在这类录制下会退回步骤截图预览，而不是按连续时间轴 seek

### 4.2 步骤截图目录
- 录制时每一步都会保存截图到 `obj/step_x.png`
- `trajectory.json` 中的 `objects` 字段指向对应截图路径
- `steps/step_x.json` 保存每一步的 JSON 事件详情

### 4.3 滚轮动作
- 连续滚轮会按时间窗口合并，减少重复步骤

### 4.4 输入动作
- 连续文本输入会合并为一个 `type` 动作
- 避免出现重复的 `press/release/type` 三重记录

### 4.5 Wait 动作
- 按时间线推进：若**下一个真实动作**距离上一时刻已超过 **1 秒**，则按秒插入 `wait`（每秒一条），避免在「等待窗口」内与后续动作时间冲突
- 每个 `wait` 固定 `1s`，画面字段复用上一真实动作的 `observation`/`objects`
- `wait` 带 `needs_review: true`，用于标注人员判断是否保留
- 结束步 `terminate` 前**不**自动补 `wait`（避免录制末尾空闲被刷成大量等待）

### 4.6 点击去抖（导出）
- 对连续过近的左/右键单击（约 150ms 内、归一化坐标差小于 0.02）只保留第一条，减轻移动过程中的误触重复

---

## 5. 录制数据结构

每条录制目录通常包含：
- `events.jsonl`：原始事件流
- `metadata.json`：设备与录制元信息
- `trajectory.json`：结构化轨迹（供标注）
- `obj/`：每步截图（`step_x.png`）
- `steps/`：每步 JSON（`step_x.json`）
- `recording.db`：OpenAdapt 原始捕获数据库
- `oa_recording-*.mp4`：OpenAdapt 导出视频

示例事件：
```json
{"time_stamp": 1234567.89, "action": "left_click", "x": 69.0, "y": 420.0}
```

---

## 6. 常见问题

### Q1: 启动录制时提示缺少 `openadapt-capture`
- 先执行 `pip install -r requirements.txt`
- 确认当前 Python 环境里可以导入 `openadapt_capture`
- 无需再安装或启动 OBS

### Q2: 标注器提示视频加载失败（code=4）
- 多为视频编码/容器不兼容
- 若该录制包含 `obj/step_x.png`，标注器会自动退回步骤截图预览
- 建议重新录制，确认 `openadapt-capture` 成功产出 `oa_recording-*.mp4`

### Q3: 切到标注页后没有加载到录制
- 可在主窗口内点击「选择目录 / 加载」手动选择录制目录
- 确认该目录下存在 `trajectory.json`

### Q4: Tauri 自动启动后端失败
- 优先配置环境变量：
  - `DUCKTRACK_BACKEND_URL=http://127.0.0.1:8000`
- 或手动在 `DuckTrack` 目录运行：
  ```bash
  python main.py
  ```

### Q5: 录制时弹黑窗并出现白色方框，像“卡死”
- 这是 Windows 控制台进入文本选择（Quick Edit）后的暂停状态，白色方框是选择区域。
- 现在发布版会优先使用 `pythonw.exe` 启动后端，避免弹出可交互控制台窗口。
- 若仍看到黑窗，按一次 `Esc` 可退出选择态并恢复进程。

---

## 7. 参考

- 原项目仓库（历史来源）：`https://github.com/TheDuckAI/DuckTrack`
