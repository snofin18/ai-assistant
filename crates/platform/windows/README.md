# assistant-platform-windows

> **铁律 7 的实现侧**：把 `assistant-platform-api` 的两个 trait（`WindowProvider` 5 方法 +
> `UiAutomationProvider` 14 方法）落到**真实的 Win32 / UIA3 客户端 COM** 上。
> `core` / `Host` **永不** `use windows::…`，它们只见 trait 与纯类型；
> 分层断言见 `crates/core/tests/arch_layering.rs`（gov §5.1 门禁 #5）。

## 职责

1. **窗口域**（`src/window/**`）：`EnumWindows` 枚举可见顶层窗口 → 按 `TargetDescriptor` 的候选链
   解析**唯一**窗口 → 查询窗口状态（最小化 / 前台 / 遮挡）→ 受策略约束的前台化 →
   GDI `PrintWindow` 单窗口截图 + UIA 密码框像素遮挡（ADR-0074）。
2. **元素域**（`src/uia/**`）：control view 树快照（`TreeOptions` 裁剪 + 指纹）、候选链解析、
   `element_bounds`（`CurrentBoundingRectangle` 的物理像素矩形）、`wait_for` 轮询、
   `read_text`（`ValuePattern` → `TextPattern` 兜底）、
   **五类写操作**（`set_value` / `edit_text` / `invoke_action` / `select` / `scroll`，每个都回读）、
   状态指纹（`FingerprintScope`）。
3. **合成输入域**（`src/input/**`，TASK-018）：`SendInput` 封装（VK 路径 + `KEYEVENTF_UNICODE` 文本路径）、
   **发送前 100% 校验前台窗口**、IME 开关状态（`is_ime_open`）。键名 → 虚拟键码、组合键按下/抬起顺序、
   UTF-16 展开、指针步骤、`SendInput` 失败分类都是**纯函数**（三平台编译并单测）；
   真实 FFI 在 `#[cfg(windows)] mod win32`。
4. **坐标域**（`src/coordinates/**`，TASK-018）：`EnumDisplayMonitors` / `GetMonitorInfoW` /
   `GetDpiForWindow` → **实际**显示器的 `CoordinateSpace`；`NormalizedPoint` → `PhysicalPoint`
   （**只经** `CoordinateSpace::to_physical`）+ 显示器归属校验 + 虚拟屏幕归一化。
5. **失败分类**（`src/error.rs`）：HRESULT / Win32 错误码 → `assistant_protocol::ErrorCode` 的**纯函数**映射。
6. **非 Windows 后端**（`src/unsupported.rs`）：macOS / Linux 上仍能编译，每个方法都返回带
   `ErrorCode` 的 `CapabilityMissing`（语义 = 本通道在当前平台不可用）。
7. **浏览器 launcher**（`src/browser_launcher.rs`，TASK-110）：校验专用 profile 根与
   Edge/Chrome 可执行文件，以固定参数和动态 `--remote-debugging-port=0` 启动；有界读取并校验
   `DevToolsActivePort`。Windows sharing violation 32 / lock violation 33 在 launch deadline
   内按尚未 ready 重试；NotFound 继续等待，ACL、非法内容与其他 IO 错误仍显式失败。
   显式 close 和 `Drop` 都走 `taskkill /T /F` + bounded wait reap。root 已进入已 reap
   终态后，`taskkill` 已返回的非零退出码只作诊断；`taskkill` 未能启动或 root 未 reap 仍显式失败。
8. **COM apartment scope**（`src/com.rs`，TASK-391）：crate-private
   `with_com_apartment` 在同步闭包内借用 guard，并以 `ComApartment<T>` 把返回值与释放责任
   绑定；错误或 panic 路径立即配对 `CoUninitialize`，成功值 drop 时再释放。UIA 用同一 wrapper
   把客户端存入线程本地状态。该能力只在本 crate 内可见，且不创建 Excel 对象。
9. **Excel COM runner boundary**（`src/excel_com_runner.rs`，TASK-401 / ADR-0111）：
   Windows 构建提供窄公共 `ExcelComRunner` handle；COM object、STA guard 与 `IDispatch`
   始终留在 dedicated worker。公共面只允许 create/PID/read-only `.xlsx` open/active-sheet
   text read/close/shutdown；`create_application` 在任何既有 `EXCEL.EXE` 下 fail closed，
   所有失败返回 typed `PlatformError`，不注册生产 Tool。
10. **Excel write calibration is test-only**（`src/excel_com_runner_write.rs`，
    TASK-407）：crate tests 内另有 writable open、`Range.Value2` scalar property put、
    `Application.Calculate` 与 `Workbook.Save`；参数只允许 blank/boolean/finite number/
    bounded non-formula text。该面不进入 production public API、ToolBus、rollback 或
    assembly，真实验收只操作本地临时副本并用完整 owned-process identity 收敛。
11. **Excel repeated-write watchdog evidence is test-only**（`src/excel_com_runner_repeat_tests.rs`，
     TASK-409）：真实 COM 10/10 每轮使用新 worker、owned process、session 和工作副本；
     ownership journal 在 writable open / Close / Quit 前落盘，外部 PowerShell watchdog
     仅在 PID、creation FILETIME、executable path 全匹配时回收进程树。该 harness 不改变
    production runner API、`tools.json`、ToolBus、rollback 或 assembly。
12. **Excel production ownership journal is platform-private**（`src/excel_ownership_journal.rs`，
    TASK-411）：schema v1 记录完整 owned-process identity、runner/session/phase 与非秘密路径；
    每个 phase 使用唯一文件，经 `.tmp + create_new + write_all + sync_all + rename` 发布。
    单 runner 最多保留 4 个活动文件，清理失败时保留 journal，完整 shutdown 成功后才删除。
    该模块不提供 watchdog、进程终止或公共 API，production Tool registration 继续 fail closed。
13. **Excel process watchdog is platform-private**（`src/excel_process_watchdog*.rs`，
    TASK-412）：独立线程不初始化 COM，只用完整 owned identity 执行 arm / graceful
    convergence / force termination / disarm。arm 时立即 capture，并以 50 ms 周期刷新
    tracked descendants；终止前从同一 process handle 复核 PID、creation FILETIME 与
    executable path，并在 256-handle / 8-snapshot 上限内收集后代。snapshot-time FILETIME
    ceiling 拒绝 snapshot 之后复用 PID；monitor error 在当前 armed lifetime 内 sticky。
    response wait、worker reap、termination wait 与 startup quarantine 分别有界；
    `OpenProcess` 的进程不存在与 access denied 显式分流，`UserInteraction` 保持，
    结构/reap/身份失败映射 `Fatal`。该层仍不接 production task runtime、ToolBus 或
    Host 崩溃后的外进程恢复。
14. **Excel save-helper recovery provider v2 is platform-private**（`src/excel_save_helper_recovery_provider*.rs`，
    TASK-442 / TASK-475 / ADR-0117 / ADR-0121 D8）：`WindowsRecoveryProvider::new(journal_root,
    shadow_root)` 显式要求并复核 canonical、本地、非 reparse、仓库外且 disjoint 的目录；
    每次 sweep 复核配置，`RecoveryRequest::journal_root` 必须与配置一致。恢复 parser 只接受
    schema v2 的 phase-specific exact shape，校验 saved ADR-0120 receipt（A1/named-range、
    scalar、fingerprint/file/shadow digest）、closing/terminal `shadow_disposition` 与 family
    identity/path/phase/disposition 一致性。D8 矩阵保留无 clean-control 证明的 early journal
    以及全部 `writing/saved` journal+shadow；`closing/terminal` 仅在 helper/Excel 已收敛且
    `none` 对应空 shadow root，或 `rolled_back/committed` 对应 receipt pre/post 文件 digest
    且该 receipt shadow 已不存在时删除 journal。provider 永不删除 shadow；每次 destructive
    action 前重读 journal，只在 helper 已退出且完整 Excel identity 匹配时终止进程树，
    任何证明/身份/终止/清理失败都保留证据并停止后续 destructive action。Host assembly 注入、
    当前 wired runtime 真实验收与 production surface 仍由后续卡关闭。

## 边界（不做什么）

- **不做**拖拽租约与坐标校准（多次采样 / 误差矩阵）→ **TASK-040**（本层只做**单次**归一化）。
- **不做**视觉验证 / OCR / 感知哈希兜底 → **TASK-042**；平台层只负责单窗口截图与像素遮挡。
- **不复制或读取用户浏览器 profile**：launcher 拒绝标准 Edge/Chrome `User Data` 根；
  不处理 Cookie、凭据、登录库或真实登录状态。
- **不做**持久 blob 装配：`capture` 生成遮挡后 BGRA 的内容地址，但 storage sink 尚未接入
  `WindowProvider`；持久化缺口登记为 `DRIFT-041-2`。
- **不做**权限判定：合成输入**不**自己判能不能发 —— 放行点是策略引擎（TASK-021）+ HITL（TASK-027）。
- **不自行关 IME**：文本路径本来就不经过 IME（`KEYEVENTF_UNICODE`），而关 IME 会改用户环境。
- **不做**策略判定（放行点是 `crates/policy`，TASK-021）、**不做**租约与淘汰（TASK-025）、
  **不做**撤销（TASK-024）、**不做**跨步骤后置断言引擎（TASK-023）。
- **不缓存**：本 crate 没有 TTL / 淘汰 / 复用逻辑（缓存归 TASK-025）。
- **不新增 `ErrorCode`**：全部复用 `assistant_protocol::ErrorCode`（新增 = ADR）。
- **不定义句柄类型**：`ResolvedWindow` / `ResolvedElement` 由 `assistant-platform-api` 定义，
  本 crate 只**组装**它们。

## 不变量

1. **句柄不跨进程**（铁律 8）：句柄类型由 `assistant-platform-api` 定义且**不派生**
   `Serialize` / `Deserialize`；本 crate 也**不新增**任何可序列化的句柄类型。
   机器校验：`tests/handle_discipline.rs`（扫 `src/**/*.rs` 的代码行 + 断言 `Cargo.toml` 不引 `serde`）。
2. **COM 对象不跨线程且有界**（本卡约束 4、TASK-220）：`IUIAutomation` 与 `IUIAutomationElement` 都不是
   `Send` / `Sync`，因此实例住在**线程本地**（`src/com.rs` 的 `APARTMENT`、`src/handles.rs` 的
   `ELEMENTS`）。元素表每线程最多保留 `MAX_THREAD_ELEMENT_HANDLES` 个句柄，超限按 FIFO 淘汰；
   `clear_thread_elements()` 可在任务边界显式释放。在别的线程用元素句柄 → **明确的
   `TargetNotFound`**，不是静默失败。COM apartment 的初始化责任由 RAII guard 统一配平；
   线程已按相反 apartment model 初始化时继续 fail-closed。
3. **写操作必有 postcondition**（铁律 4）：`set_value` / `edit_text` / `invoke_action` /
   `select` / `scroll` 全部回读；不一致 → `VerifyFailed`，**绝不**返回 `Ok`。
4. **未识别的失败不降级**（铁律 1）：未知 HRESULT / Win32 码 → `Fatal`（**不是** `Transient`，
   那会诱导无意义重试）；「本通道不支持该 pattern」→ `CapabilityMissing`（**不是** `Fatal`）。
5. **三类定位失败可区分**：`TargetNotFound` / `TargetAmbiguous` / `TargetUnresponsive`。
6. **本地化属性不得作主 selector**（ADR-0022 D4）：`Name` / `AccessKey` / `AcceleratorKey` /
   `LocalizedControlType` / `ItemStatus` 只作**最低分兜底**并标 `locale_dependent`
   （`src/selector.rs` 按 §6.3 自动降权 ×0.5）。
7. **纯函数优先**：候选排序 / 歧义判定 / 错误分类 / SHA-256 / 句柄编解码都是纯函数，
   三平台 CI 都能单测（不依赖真实应用，ADR-0019 N1）。
8. **遍历用显式栈**：UIA 树的深度不受本层控制，递归在深树上会**栈溢出**（abort，不是
   `Result`）→ 违反铁律 1，因此 `src/uia/tree.rs` 用显式栈。

## 测试

| 位置 | 覆盖 |
|---|---|
| `src/**` 的 `#[cfg(test)] mod tests` | 纯逻辑：错误映射、候选排序 / 歧义裁决、control type 正反表**逐项遍历**、句柄编解码、文本编辑偏移（含多字节）、`unsupported` 后端；**TASK-018** 另加：键名 → 虚拟键码（含负向）、组合键顺序与**逆序抬起**、UTF-16 代理对、指针步骤（含 `DragTo` 缺释放点的负向）、DPI → 缩放、显示器**半开区间**命中、混合 DPI 归属（收敛 + 歧义）、虚拟屏幕归一化、`SendInput` 失败分类（UIPI / 87 / 队列被阻塞 / 未识别） |
| `src/com.rs` 的 `com::tests` | 新线程 `S_OK`、同线程嵌套 `S_FALSE`、闭包错误、panic、MTA 预初始化五类 apartment 路径；`ComApartment<T>` 绑定值/guard 防止单独逃逸，每条释放路径结束后同线程可重新初始化 MTA，且 guard 通过 `PhantomData<Rc<()>>` 禁止跨线程移动 |
| `tests/handle_discipline.rs` | **铁律 8** 的机器校验（正向 + **负向**，ADR-0019 N1） |

- **不依赖真实应用**：单测只用纯函数 + COM 可用性探测；拿不到 `IUIAutomation` 的用例
  **显式打印跳过原因**（`writeln!(stderr, ...)`），**不静默通过**。
- **生产代码零 `#[allow]`**（唯一例外见「关于 `unsafe_code`」）：`[lints]` 继承 workspace，
  `unwrap_used` / `expect_used` / `panic` / `indexing_slicing` 都是 `deny`。少数测试模块仅为
  panic/unwind 断言显式放开 `expect_used` / `panic` / `unwrap_used`，不影响生产路径。
- **真机验收**（真实记事本，Windows 11 25H2）是**人类在本机跑的手工验收**（Q4 / Q3 裁决），
  结果贴在 `tasks/TASK-017-platform-windows-uia-provider.md` §3 与
  `tasks/TASK-018-platform-windows-synthetic-input-ime.md` §3，**不作为 CI 门禁**。

## 已知限制

- **COM 单线程**：所有 UIA 调用必须发生在**解析元素的那个线程**上（线程本地 apartment +
  线程本地元素表）。跨线程使用元素句柄会得到 `TargetNotFound`。**不提供**线程池调度或
  跨线程搬运（那需要显式的 marshal 设计，归后续卡）。
- **Excel COM runner 仍非 production Tool boundary**：TASK-401 已提供公共 handle、真实 COM
  单工作簿 open/read/close/shutdown 与 ignored 人工验收；TASK-411 已补 platform-private
  production ownership journal，TASK-412 已补进程内独立 watchdog、完整身份复核与有界
  verified process-tree termination。Host 整体崩溃后的 helper-process 恢复、production
  task-end caller、完整 `ExcelT21Runtime` 域映射与 production Tool registration 仍由后续卡负责。
- **Excel write surface 仍不生产化**：TASK-407 的 writable open / scalar put /
  recalculate / save 只在 `#[cfg(test)]` 校准模块存在；单次真实临时副本验收已覆盖
  `.Value2/.Formula` raw shape、save digest 与 shadow restore。TASK-409 已补 test-only
  10/10 重复运行、失败注入、ownership journal 与外部 watchdog；TASK-411 的 production
  journal 与 TASK-412 的进程内 watchdog 已组合为私有 cleanup primitives，但真实 task-end
  触发、Host 崩溃恢复、production Tool registration 与完整 runtime 装配仍未完成。
- **Excel save-helper contract model 仍为 test-only**（TASK-422）：`#[cfg(test)]`
  模块验证 ADR-0113 的封闭消息集、请求边界、六相位状态机、helper/Excel identity 与
  Host/helper crash recovery 判定；不启动 helper、不创建 NamedPipe、不调用 COM，也不增加
  production Tool/ToolBus/`tools.json`/rollback/assembly surface。
- **Excel save-helper process handshake 是独立进程骨架**（TASK-423）：
  `assistant-excel-save-helper` binary 只接受固定 CLI 参数，复用一个本机
  NamedPipe、`assistant-ipc` framing/token/version 校验和客户端 image 白名单；
  真实子进程测试捕获 PID、creation FILETIME、executable path，并覆盖错误 Host、
  错误 token、无效参数与二进制成功握手。该骨架不启动 Excel/COM，不实现控制消息、
  journal、save/rollback 或 production Tool surface。
- **Excel save-helper control envelope / phase journal 是私有 v2 contract**
  （TASK-424 / TASK-473 / ADR-0121）：用仓库既有有界 JSON parser 验证八个封闭
  message kind（含 `finalize_saved`）、start-session 受信 helper identity 绑定和六相位
  journal；journal 使用 create-new、fsync 与每 session 8 文件硬上限。`saved` 必须携带
  exact 同源 `save_receipt`，`closing/terminal` 必须携带 `shadow_disposition`，旧 v1
  仅保留历史/测试解析证据；收到任何 `execute_scalar_save` 时先在验证前永久 latch
  `save_attempted`，`Saved -> close` 与尝试保存后的 `Writing -> close` 均 fail-closed。
  该私有契约仍不接 production Host supervisor/client，不增加 ToolBus、`tools.json`、
  rollback recipe 或 assembly surface；Host launch/recovery 继续由后续卡关闭。
- **Excel save-helper `execute_scalar_save` payload 现在是 exact typed input**
  （TASK-454 / ADR-0120）：私有 payload parser 只接受 exact
  `operation/workbook_path/selector/scalar`，覆盖 scoped named range、A1 name/ordinal、
  1-based Excel bounds、4096-cell、255-byte names、finite number 与非公式 text。payload
  workbook path 在相位推进前与 `start_session` 逐字绑定；失败不发布 journal。named range
  的实际 COM bounds、scalar 写入、shadow、Save、readback、digest 与 receipt 已由
  TASK-457..461 分步落地，helper runtime 装配由 TASK-463 完成。
- **Excel save-helper scalar save 现在有显式执行门**（TASK-455）：`ControlSession` 只有在
  private `ScalarSaveExecutor` 返回成功后才会从 `writing` 进入 `saved`。该门最初由
  `UnavailableScalarSaveExecutor` 提供 fail-closed 默认；TASK-463 起真实 helper binary
  注入共享 COM runtime，旧兼容/测试入口仍保持 unavailable。失败保持原 phase、journal 与
  request-id 窗口，不会出现未执行 Save 却返回 accepted/saved 的伪成功。
- **Excel save-helper scoped range resolution bridge**（TASK-456 / ADR-0120）：
  `ExcelComRunner` 新增 `#[doc(hidden)]` 的
  `resolve_save_helper_range_for_helper`。它只接受 A1 或带必填 scope 的 named range，
  校验 workbook handle/session 后在专用 STA worker 上以 exact scope/name 唯一解析 COM
  `RefersToRange`，要求 single rectangular area，并按实际 Row/Column/Rows/Columns 返回
  canonical worksheet、`$A$1`/`$A$1:$B$2`、bounds 与 `<=4096` cell count。该桥不写
  `Value2`、不 Calculate/Save、不创建 shadow/digest/receipt 或模型可见 Tool；真实
  scalar-save executor 的接线由 TASK-463 完成。
- **Excel save-helper shadow and stable file digest evidence**（TASK-457 / ADR-0120）：
  doc-hidden private store 只接受 helper 显式本地空 root，捕获 `<=32 MiB` 的 canonical
  `.xlsx` 影子副本，强制 8 个 active shadow 与配置字节预算，以 create-new/sync 发布并
  回读验证 `shadow_file_sha256 == pre_file_sha256`；返回的 evidence 不含物理路径，失败
  不自动删除 shadow；create-new 后即使 write/sync 失败也计入 active 记录且不会被
  验收或清理，同 request id 绑定不同证据返回 `VerifyFailed`，公开错误不泄露物理路径。
  显式 `cleanup_verified` 仅在后续 rollback/fingerprint 验证后复验 digest 再清理。
  `read_stable_workbook_file_sha256` 在 `(0,3s]` 内要求连续两次有界读取一致，入口或后续
  transient missing/locked/empty 均在循环内重试，持续漂移或超时返回 `TargetUnresponsive`。
  该卡不写 Value2、不 Save、不接 receipt/journal/helper executor 或 production Tool surface。
- **Excel save-helper closed scalar write and Save bridge**（TASK-458 / ADR-0120）：
  doc-hidden save-helper bridge 新增 closed `ExcelSaveHelperScalar`（blank、boolean、finite
  number、非空 bounded non-formula text）和 path-free `ExcelSaveHelperScalarReadback`。
  `write_save_helper_scalar_for_helper` 在 worker 上重新解析精确 selector、要求实际 resolved
  range 与 expected 完全一致后才写 `Range.Value2`、调用 `Application.Calculate` 并回读
  Value2/Formula；`save_workbook_for_save_helper` 是独立的窄 Save 命令，write 命令不会隐式
  Save。readback 构造强制 mode、rows/columns、cell count 与 canonical address 一致；invalid
  scalar/selector、stale/foreign handle 均在 backend 前 fail-closed。该卡不创建 shadow、
  不计算 digest/fingerprint、不写 receipt/journal、不装配 executor 或 production Tool surface。
- **Excel save-helper scalar-save executor orchestration**（TASK-459 / ADR-0120）：
  doc-hidden `execute_save_helper_scalar_save` 通过窄 backend 端口按 ADR-0120 顺序编排
  owned identity 验证、range resolution、pre metadata fingerprint、真实 shadow capture、
  closed scalar write/Calculate/row-major Value2+Formula 回读、精确 scalar 校验、独立
  Save、stable post-save file digest、post metadata fingerprint、retained shadow 复验与
  helper UTC timestamp，并返回 path-free typed `ExcelSaveHelperScalarSaveReceipt`。
  canonical row-major readback digest 强制形状/模式/坐标顺序并使用 `sha256:<64hex>`；
  invalid input、range mismatch、aggregate bound、readback/digest/shadow 错误均在副作用
  前或对应阶段 fail-closed，失败保留 shadow。该卡未接 `ControlSession`、helper binary、
  COM backend、receipt JSON/journal、rollback 或 production Tool surface。
- **Excel save-helper COM runner scalar-save backend**（TASK-460 / ADR-0120）：
  doc-hidden `ExcelComRunnerSaveHelperScalarSaveBackend` 将 TASK-459 的
  `ExcelSaveHelperScalarSaveBackend` 完整映射到现有 worker commands：先验证请求与 owned
  workbook handle 的 canonical path 一致及 ownership，再依次执行 range resolution、
  metadata fingerprint、closed scalar write/readback、独立 Save 与 handle path 上的 stable
  post-save digest；`ExcelComRunner::execute_save_helper_scalar_save_for_helper` 继续调用
  TASK-459 orchestration，由调用方显式持有 shadow store。fake COM + 真实临时
  workbook/shadow 测试覆盖成功顺序、path mismatch、stale/foreign handle、invalid
  request/timeout、write/Save/post-digest 失败与 receipt 不泄露正文或 shadow root。该卡
  仍不接 ControlSession、helper CLI/JSON/journal、rollback 或 production surface，也不
  启动真实 Excel。
- **Excel save-helper receipt JSON and journal/response binding**（TASK-461 / ADR-0120）：
  新增 doc-hidden exact receipt JSON encoder 与 request-bound validator。validator 绑定
  envelope request id、workbook path、request selector/scalar、A1 worksheet name/ordinal、
  named-range name/scope，重建 canonical `$A$1`/`$A$1:$B$2` 并解析地址反算 rows/columns/
  cell_count，同时校验 7 个 fingerprint、shadow/pre equality、bounded names 与 helper
  time。校验后保存单一 typed `ValidatedSaveReceipt`；`saved` journal 与 accepted
  response 都由该 typed 源确定性渲染，response 通过 `assistant-ipc` `LocalControlPayload`
  结构构造，测试锁定 exact 字段并把编码结果与 journal fixture 对齐；`DRIFT-461-1` 记录
  与自拟 single-`JsonValue` 规则在 `handle_discipline` 禁词门禁下的收敛。其他
  phase/control-closed response 不携带 receipt；失败在 phase/journal 前返回
  `VerifyFailed`。本卡未接真实 `WindowsWritableWorkbookOpen`/executor/CLI shadow-root，
  不启动真实 Excel，production surface 继续关闭。
- **Excel save-helper private runtime 已接入真实 COM scalar-save**（TASK-463 / ADR-0120）：
  `ExcelSaveHelperRuntime` 将 `WritableWorkbookOpen` 与 `ScalarSaveExecutor` 合并为单一
  runtime；真实 `assistant-excel-save-helper` 持有同一 `ExcelComRunner`、workbook handle、
  mutex、kill-on-close job 与 `ExcelSaveHelperShadowStore`。`open_writable` 在 path lease /
  Excel 创建前要求原始 workbook path 已 canonical；`execute_scalar_save` 在 COM 前再次
  canonical 校验、比对 control identity 与 owned handle，再把 typed payload 转为
  TASK-459 request，执行 3 秒稳定 post-save digest 并以 TASK-461 encoder 返回 exact
  receipt JSON。CLI 新增必需 `--shadow-root`：1 KiB、本地绝对路径，拒绝 UNC/verbatim/
  `://`/原始点组件/尾随点或空格/映射远程盘以及 canonicalize 后的 UNC/reparse 目标，
  以 canonical identity 拒绝与 journal root 相等或父子重叠，并在 shadow store 打开后
  复查。supervisor 固定 12 参数并执行同等校验。旧 writable-open / `ControlSession`
  兼容入口仅保留测试路径并使用 `UnavailableScalarSaveExecutor`；不启动真实 Excel，
  production `tools.json`/ToolBus、rollback 与 assembly 继续关闭。
- **Excel save-helper rollback core is private and verified**（TASK-464 / ADR-0120）：
  shadow store 私有校验 retained shadow/request/path 绑定、`shadow_file_sha256 ==
  pre_file_sha256`、当前目标 `post_file_sha256` 与 restore 前真实字节 digest；doc-hidden
  rollback core 固定执行 owned identity → post metadata fingerprint → 稳定 post file
  digest → shadow/target 预复验 → close backend → close 后稳定 post digest → 原子恢复 →
  verified cleanup。恢复使用同目录 create-new/synced temp、目标 backup 与 hard-link
  publish；任何回退删除前复核目标仍等于本次发布的 pre digest，用户漂移时保留 target、
  backup 与 shadow 并返回 `VerifyFailed`；hard-link 不可用时使用 create-new/synced
  copy 恢复且目标重现时不覆盖。仅在 restored digest 精确匹配 pre 后调用
  `cleanup_verified`。`rollback` payload 在 runtime 未接线前显式返回
  `CapabilityMissing`，不推进 phase/journal；真实 COM rollback backend、ControlSession/
  helper binary 接线、ToolBus 与 production surface 仍在后续卡关闭。
- **Excel save-helper COM rollback backend is private**（TASK-465 / ADR-0120）：
  doc-hidden `ExcelComRunnerSaveHelperRollbackBackend` 绑定现有 owned runner/workbook
  slots 与期望 canonical path；前置路径/ownership/fingerprint 失败不消费 slots 并在 COM
  前 fail-closed；`close_for_rollback` 取出 runner/workbook 后无论 `close_workbook` 成败
  都执行 `shutdown`，保留主 typed error，双失败合成 `Fatal`，并将 close/shutdown 失败
  暴露为 cleanup incident。真实临时 workbook/shadow + `ExcelComRunner::spawn` fake COM
  8 项后端测试覆盖成功恢复/slots 消费、path mismatch、缺槽位、ownership/fingerprint
  失败、close 单/双失败与 quit 失败证据保留；不改 ControlSession/runtime/binary 或
  production surface，不启动真实 Excel。
- **Excel save-helper rollback is wired through the private control runtime**（TASK-466 /
  ADR-0120）：`ControlPayload::Rollback` 只接受 exact `{"operation":"rollback"}`；
  `ExcelSaveHelperRollbackExecutor` 并入 `ExcelSaveHelperRuntime`，成功 save 的
  `ValidatedSaveReceipt` 独立保留跨 heartbeat，closing/terminal journal 成功提交后才清空。
  rollback 失败不推进 phase/journal、保留 receipt，并显式调用 runtime cleanup；cleanup
  再失败时返回 `Fatal` 合并错误并置 cleanup incident。真实 helper runtime 校验
  control/owned identity 后把 receipt 交给 rollback core/COM backend，并在消费 runner 后
  保留 job 到进程退出、释放 mutex。`Closing -> Shutdown -> Terminal` 必须 cleanup 成功
 才发布 terminal；server 在发送 terminal response 后有界 drain、关闭 transport 并成功
  退出。42 项 control/runtime 测试与 server 终端 fake-transport 集成测试通过；不启动
  真实 Excel/COM，production surface 继续关闭。
- **Excel save-helper `finalize_saved` closes committed saves without residual shadows**
  （TASK-473 / ADR-0121 D6）：真实 Windows runtime 在 stable post-save digest 等于
  receipt `post_file_sha256` 后，复核 retained shadow id 与 pre/shadow digest，调用
  `cleanup_verified` 删除 shadow 并确认 `evidence` 返回 `TargetNotFound`；只有 closing
  journal 发布成功才把 `Saved` 推进到 `Closing(committed)`，再由 `shutdown` 继承同一
  disposition 到 `Terminal`。rollback 发布 `Closing(rolled_back)`；finalize/rollback 失败
  返回 typed error 并保留原 phase、saved receipt、journal 与 cleanup incident，不关闭
  Excel、不改 workbook、不调用 Save，也不开放 production surface。
- **Excel save-helper Host client is now production-private**（TASK-474 / ADR-0121 D5）：
  `assistant-platform-windows` library-private `excel_save_helper_supervisor` 与
  doc-hidden `excel_save_helper_client` 提供显式配置的 `ExcelSaveHelperClient`。配置校验
  canonical 本地 PE image、已存在且非 reparse/仓库外的 journal/shadow roots、roots
  disjoint 与 100..=30000 ms timeout；launch 仅使用固定 12 参数 CLI，CSPRNG pipe
  nonce 与 64-byte token 只经 child environment 传递，stdio 全 null 并设置
  `CREATE_NO_WINDOW`。client 捕获真实 helper PID/FILETIME/executable path，在进程内
  强制最多一个 active writable helper 与一个 in-flight request，每次请求生成唯一 id
  和绝对 deadline，校验 IPC correlation、phase/operation、closed response shape、
  helper identity、open Excel identity 与 receipt/range/digest 同源绑定。spawn 后任意
  失败与 Drop 均终止整棵 helper tree 并 reap；进程内真实 helper 集成测试只覆盖
  `start_session -> heartbeat -> shutdown(control_closed)`、第二路 spawn 前拒绝和
  Drop 回收，不启动真实 Excel/COM，也不开放 ToolBus、`tools.json`、rollback recipe
  或 production assembly。
- **Excel T2.2 session token and explicit client termination are production-private**
  （TASK-477 / ADR-0121 D5/D7）：`generate_excel_t22_session_token()` 通过既有 OS CSPRNG
  生成 64 字符小写 hex opaque token，满足 32..=128-byte 边界且不进入命令行、日志或
  journal。`ExcelSaveHelperClient::terminate()` 同步终止并 reap 自有 helper 树、保留
  durable early journals，仅在终止与 pipe close 均成功后清空 session 与全 Host
  active-helper permit；终止或关闭失败保留所有权并返回 typed `Fatal`。agent-core
  binary composition root 的私有 Windows adapter 只由专用 worker 线程独占该非 `Send`
  client，不新增 `unsafe impl Send`，且不开放 functional assembly 或 ToolBus。
- **Excel save-helper abort gives in-flight cleanup a bounded grace window**
  （TASK-480 / ADR-0121 D5/D8）：`ExcelSaveHelperClient` 的 abort/terminate 路径先关闭
  control pipe，让 in-flight helper 完成当前请求、观察 broken pipe 并执行自清理
  `cleanup_open`，再以 15 秒有界窗口等待退出；仅在仍不退出时才兜底终止 helper tree。
  真实 Open timeout 验收证明 COM 启动的 Excel 可能不在 helper Job Object 内；立即
  `taskkill /T` helper 会留下无身份 journal 可恢复的孤儿 Excel。该修复只改失败清理
  顺序，不改变成功路径、公共 API、schema 或 production surface。
- **Excel save-helper real acceptance harness is default-ignored**（TASK-468 /
  ADR-0113 / ADR-0118 / ADR-0120）：`tests/excel_save_helper_real_acceptance.rs`
  启动真实 `assistant-excel-save-helper`，通过认证 local-control IPC 发送
  `start_session -> open_writable -> execute_scalar_save -> heartbeat -> rollback ->
  shutdown`，并在真实临时 `.xlsx` 副本上核验 layered receipt、稳定 post-save digest、
  精确字节恢复、六个 v2 phase journal（`closing/terminal` 必须为
  `shadow_disposition=rolled_back`）、shadow cleanup、helper exit 与最终
  `EXCEL.EXE=0`，并校验六个 journal 与 helper/Excel identity、request id、workbook
  path、时间戳及 accepted save response/receipt 的同源绑定。普通 `cargo test` 只运行
  exact payload、配置失败、receipt/journal drift、缺失或漂移 disposition 单测；真实场景需显式
  `--ignored` 且人类在场，并先确认 `EXCEL.EXE=0`：
  `$env:EXCEL_SAVE_HELPER_ACCEPTANCE_WORKBOOK = '<local .xlsx>'` 后执行
  `cargo test -p assistant-platform-windows --test excel_save_helper_real_acceptance -- --ignored --nocapture --test-threads=1`。
  workbook 必须是存在且不超过 32 MiB 的本地 `.xlsx`；未设置
  `EXCEL_SAVE_HELPER_ACCEPTANCE_EVIDENCE_DIR` 时使用系统临时目录，若设置则必须是
  绝对本地路径，空值、相对路径、UNC 或映射网络盘 fail-closed。每轮证据（工作簿副本、
  journals、shadows、`acceptance.log`）保留不删。该 harness 属 test-only，不接
  production ToolBus、`tools.json`、rollback recipe 或 assembly。
- **Excel save-helper Host supervisor is still a test-only integration harness**
  (TASK-425): the real-binary launch tests reuse the fixed CLI, `assistant-ipc` handshake,
  and complete PID/creation FILETIME/executable-path identity. Identity-capture failure,
  timeout, and explicit termination paths reap within bounds. Recovery journal parsing is
  exact-field schema v2 and never cleans Excel while the helper remains live. This harness
  does not connect to production Host runtime, task-end caller, COM save, `ToolBus`,
  `tools.json`, rollback, or assembly.
- **Excel save-helper local-control loop is now real-process test-only** (TASK-434 /
  TASK-435 / TASK-436 / TASK-437 / TASK-438 / ADR-0115 / ADR-0116): the binary negotiates the local-control capability, captures
  its own complete identity, and serves `start_session -> heartbeat -> shutdown`.
  A permitted control-only shutdown returns a correlated `control_closed` response,
  retains starting/open journal, and exits successfully without publishing `terminal`.
  The test-only supervisor now removes exactly one matching starting/open journal pair
  after `control_closed`, complete helper exit, null Excel identity, and exact identity
  revalidation. Any foreign journal, later phase, or partial deletion fails closed.
  A real crash-before-clean-shutdown test now verifies that early journals remain without
  `control_closed`; recovery selects Excel termination only for a matching Excel identity.
  A fixed test harness now terminates the selected process only after re-reading creation
  time and executable path from the same .NET `Process` object. TASK-438 extends the
  verified termination to the whole process tree with `taskkill /T /F` and verifies both
  root and known descendant convergence. Production supervisor wiring remains follow-up work.
- **Windows process-tree fixtures use a project-owned sleeper** (TASK-462): the
  recovery-provider, watchdog, and supervisor-binary tests launch the test-only
  `assistant-test-sleeper` binary, which spawns one direct child copy of itself, keeps
  the root alive while the child sleeps, publishes the child PID when requested, and
  fails explicitly without a GUI, shell, network, or user input. Descendant detection
  matches only that project image; no external sleep tool or PowerShell/cmd wrapper is
  involved. Each fixture's `Drop` terminates the verified tree and waits for root and
  descendant PIDs to disappear. TASK-484 adds a bounded `--probe <pid>` mode using
  `OpenProcess + GetProcessTimes + QueryFullProcessImageNameW` for acceptance harnesses
  that must not depend on PowerShell; missing processes use a distinct exit code, and
  `--terminate` still verifies the complete identity before termination. This is
  test-only infrastructure; production watchdog, recovery, public APIs, dependencies,
  and schemas are unchanged.
- **Excel save-helper phase identity is part of the private v2 journal schema** (TASK-427 /
  TASK-473 / ADR-0114): `request_id` and an absolute `.xlsx` `workbook_path` are required in
  every phase. `excel_identity` may be `null` only for `starting/open`; it must be
  complete for `writing/saved/closing/terminal`. Recovery never kills Excel from a
  null identity: it waits while the helper matches and otherwise returns incident.
  This remains a private contract and does not open production control or Tool surface.
- **Excel save-helper Windows recovery provider v2 尚未接入 production Host assembly**
  （TASK-442 / TASK-475）：`WindowsRecoveryProvider::new(journal_root, shadow_root)` 已实现
  v2 family/receipt/proof 校验与 D8 journal 清理；production composition root 仍须显式
  注入 roots/provider 并对接当前 runtime 的 startup/task-end/shutdown，真实 Host
  kill/restart、helper crash、`EXCEL.EXE=0` 验收仍由后续人类在场卡完成。
- **UIPI（完整性级别）**：目标进程完整性级别高于本进程时，`ElementFromHandle` 等调用返回
  `E_ACCESSDENIED` → `PlatformPermission`。**不**自动提权、**不**绕过。
- **无缓存**：每次属性读都是一次跨进程 COM 调用（**未使用** `IUIAutomationCacheRequest`）。
  重复读同一元素会重复付往返代价；缓存 / 淘汰归 TASK-025。
- **launcher readiness 只容忍 sharing / lock violation**：Windows 错误 32 / 33 代表浏览器仍可能
  持有 `DevToolsActivePort`，由既有 launch deadline 有界收敛；其他 ACL、非法内容或 IO 错误
  不重试。该分类不证明真实浏览器完成 T5.1，真实 GUI 验收仍由人类执行。
- **`invoke` 的后置条件是"弱"的**：`InvokePattern::Invoke()` 的效果是**应用语义**
  （打开对话框、提交表单…），UIA 层没有通用判据 —— 本层只能验证"元素仍可达"。
  应用语义级断言归 **TASK-023**（后置断言引擎）。其余动作
  （`toggle` / `expand` / `collapse` / `select` / `focus` / `scroll_into_view` / `scroll`）
  都有**强**后置条件（状态确实变了）。
- **`TitleRegex` / `NameRegex` 实为子串匹配**：本卡不引入 regex 引擎（加依赖 = 漂移触发器 ①），
  改用 UIA 原生 `PropertyConditionFlags_MatchSubstring`。**只可能漏命中，不会假命中**
  （漏命中 → 链继续往下走 → 最终 `TargetNotFound`，是明确失败）。
- **元素句柄表有硬上限**（TASK-220）：`src/handles.rs` 的线程本地表最多保留 4096 个句柄，
  超限按最旧优先淘汰并立即 Drop COM 引用；任务边界也可调用 `clear_thread_elements()` 显式清空。
- **`is_occluded` 是近似判定**：取窗口矩形中心点，看该点最上层窗口的根祖先是不是本窗口。
  部分遮挡 / 非矩形窗口 / 透明覆盖层会误判；它**偏保守**（宁可报"被遮挡"）。
- **`wait_for` 不可取消**：固定 50 ms 轮询 + 显式截止时间，**没有**取消通道
  （架构 v2 §6.5 的"等待期间可取消"归 Host / TASK-019）。
- **`resolve_element` / `wait_for` 的 scope = 已解析窗口（已解决）**：按 **ADR-0043**，两个入口的
  第一个参数都是 `&ResolvedWindow`，搜索起点是该窗口的 UIA 根元素（`ElementFromHandle`），
  **不再**从桌面根搜。`wait_for` 仍是「先 `Children` 再 `Descendants`」，但作用域改到 scope 子树内。
  原桌面根搜索实测中位数 1.53 s（见下「性能」）；**PL-068** / **DRIFT-017-7** 已关闭。
- **`capture` 已实现单窗口 GDI 路径（ADR-0074）**：主通道 `PrintWindow(PW_RENDERFULLCONTENT)`；
  `PrintWindow` 失败且窗口未遮挡时才用 `BitBlt` 回退，遮挡场景拒绝回退以防截到别的窗口。
  最小化 / 零尺寸 / 句柄失效 / 权限拒绝都显式返回既有错误码；不返回空图。
- **`capture` 的内容地址尚未接 storage sink**：返回的 `ImageRef.blob_id` 是遮挡后 BGRA
  的 SHA-256 内容地址，但平台层没有 storage 句柄，不能在不改公共 trait 的前提下写库；
  `DRIFT-041-2` 未裁决前不得把它宣称为已持久化 blob。
- **`element_bounds` 的坐标语义固定为全局虚拟屏物理像素**（ADR-0085）：返回值必须与调用方
  显式传入的 `CoordinateSpace` 一起校验；混合 DPI / 跨屏矩形若无法由单一空间描述，调用方
  必须 fail-closed，不得猜测。
- **硬件合成窗口可能得到黑图**：部分 DirectComposition / 高保护窗口对 `PrintWindow` 只返回黑帧；
  GDI 无法在所有应用上可靠判定“黑帧”是真实内容还是渲染拒绝。真机验收必须覆盖目标应用；
  后续可评估 Windows.Graphics.Capture。
- **合成输入是 L4（最后手段，TASK-018 已落地）**：`pointer_action` / `key_action` 会抢用户的鼠标键盘，
  且**要求目标窗口在前台**（不一致 → 先 `SetForegroundWindow` + **回读**，仍不一致 →
  `TargetUnresponsive`，**绝不盲发**）。调用方**必须**先试 L1（`set_value` / `edit_text` /
  `invoke_action`）~ L3（无障碍接口）。
- **`pointer_action` 只能保证坐标正确，不能保证「点到的就是预期窗口」**：它仍不带目标窗口，
  点击落在**屏幕坐标**上。混合 DPI 多屏归属已按 **ADR-0067** 显式化：调用方为起点传
  `CoordinateSpace`，`DragTo` 释放点携带自己的 `drop_coordinate_space`；平台校验设备名、
  物理像素单位、scale 与有效 DPI 一致，并要求换算后的物理点落在已枚举显示器内。
- **IME 处理只做两件事**：① 文本写入走 `KEYEVENTF_UNICODE`（**绕过** IME 组字与键盘布局，
  所以「IME 开着也能正确写入」）；② `is_ime_open` 只**报告** IME 开关状态。
  本层**不**关 IME、**不做**候选窗 / 编码转换（完整 IME 交互不在本卡范围）。
- **`SendInput` 的返回值不是「目标处理了几个」**：它只是「**插入输入队列**的事件数」；不符即报错
  （UIPI → `PlatformPermission`，参数错误 87 → `ToolInvalidArgs`，队列被阻塞 → `TargetUnresponsive`）。
  真正的「结果确实变了」由 TASK-023 的后置断言引擎判。
- **`KeyTarget::Element` 要求 UIA 回读确认焦点**：`SetFocus` 之后回读 `HasKeyboardFocus`，
  为假则报 `TargetUnresponsive`（`SetForegroundWindow` 只改 z 序，不保证焦点在控件上）。
- **非 Windows 后端**：`src/unsupported.rs` 的每个方法都返回 `CapabilityMissing`；
  平台无关的**输入校验**仍会先跑（空候选链 / 无条件 query → `ToolInvalidArgs`），
  因为坏输入在哪个平台都是坏输入。
- **CDP runtime 已接入 loopback transport（TASK-109 / TASK-332 / TASK-334）**：
  `RuntimeCdpProvider` 通过真实的 `/json/list` HTTP discovery 与 RFC 6455 WebSocket
  实现 `connect`、`navigate`（含 network-idle 窗口）和 `evaluate_dom`；host 只允许
  `127.0.0.1` / `localhost` / `::1`，响应体、target 数、DOM、帧与超时均有硬上限。
  响应声明 `Content-Length` 时只读取精确 body，不等待 server 主动关闭连接。
  WebSocket upgrade 的 101 状态行按 HTTP version + status code 解析，不绑定 reason phrase；
  `Upgrade`、`Connection`、`Sec-WebSocket-Accept` 与 16 KiB handshake 上限仍逐项校验。
  `evaluate_dom` 执行经过 handler 校验的 JavaScript expression，而不是把源码字符串当结果；
  CDP exception、缺失/非字符串 result value 与非法 snapshot JSON 均显式 `VerifyFailed`。
  TASK-110 另提供专用 profile launcher
  与进程树回收；production handlers、click、截图、下载目录与 close 仍未接入；这些操作继续显式
  `CapabilityMissing`，不得把 transport 单测当作 TASK-056 真机证据。
- **歧义策略收敛为唯一一种（已解决）**：按 **ADR-0044**，`OnAmbiguous` 只保留 `ErrorAndAsk`，
  多命中一律报 `TargetAmbiguous`（fail-closed，铁律 1）；`HighestScore` 已删除（它在候选链模型里
  不可实现：分数属于**候选**，不属于命中元素）。架构 v2 §6.6 其余 3 种策略各有归属层
  （见该节「各策略的归属层」）；**PL-069** 已关闭。

## 性能（实测值）

**Spike A 预算**（`docs/spike-reports/SPIKE-A.md` §3 / §7，真实记事本 11.2607.14.0、32 节点树）：

| 操作 | Spike A 实测 | 预算 | 余量 |
|---|---|---|---|
| 全窗口树遍历（32 节点） | 17.0 ms（复跑 15.3 ms） | ≤ 800 ms | 47× |
| 局部搜索编辑区 | 1.5 ms（复跑 1.2 ms） | ≤ 200 ms | 133× |
| `ValuePattern` 读 / 写 | 0.11 ms / 4.79 ms | — | — |

**本 crate 的实测值**（2026-09-24，本机：Windows 11 25H2 build 26200.9457、rustc 1.98.1、
真实记事本 11.2607.14.0；`TreeOptions::new(None, true)`；两次独立运行）：

| 操作 | 实测中位数（min / max） | 与 Spike A 预算对比 |
|---|---|---|
| `snapshot_tree`（**38** 节点，含离屏） | **30.5 / 39.8 ms**（n=5，min 28.8 / 32.5，max 154.1 / 144.7） | ≤ 800 ms → **20× 以上余量**；比 Spike A 的 17 ms 慢约 1.8~2.3×（同数量级；节点数也从 32 涨到 38） |
| `fingerprint(WholeWindow)` | **28.7 / 31.6 ms** | 同上（它就是一次完整遍历 + SHA-256） |
| `resolve_element`（`ClassAndRole` = `RichEditD2DPT` + `Document`） | **1531.5 / 1530.4 ms**（n=10，min 1520.4 / 1520.9，max 1730.9 / 1712.2） | ⚠ **超出** Spike A 的「局部搜索 ≤ 200 ms」判据 **7.6×** —— 根因是**从桌面根**搜索（PL-068 / DRIFT-017-7），**不是** UIA 本身慢；该值是 **ADR-0043 落地前**（scope 尚未传入）的实测，落地后应复测（预期回到窗口子树量级） |
| `read_text`（`ValuePattern`） | **0.22 ms** | 与 Spike A 的 0.11 ms 同数量级 |

**失败分类在真机上各复现一例**（铁律 1：可区分、不混淆）：失效窗口句柄 → `TargetNotFound`；
`AutomationId` 不存在的元素 → `TargetNotFound`；未知角色名 → `CapabilityMissing`；
低质量兜底 selector（`TitleRegex` 子串 `e`）多命中 → **`TargetAmbiguous`**；
`wait_for` 超时 → `TargetUnresponsive`。

> 真机复现按 Q4 裁决**不作为 CI 门禁**；上表是**一次手工验收的记录**，不是回归基线。
> `resolve_element` 的 1.5 s **不是**「性能已达标」的证据 —— 恰恰相反，它是 **PL-068 的代价证据**。

## 关于 `unsafe_code`

根 `Cargo.toml` 的 `[workspace.lints.rust] unsafe_code = "deny"` 是给 core / policy / task-engine 的
默认值。本 crate 是**铁律 7 指定的唯一 FFI 层**，调用 `windows` crate 必须 `unsafe`，
因此 `src/lib.rs` **crate 级**放开一次（而不是散落几十处 `#[allow]`），且**每个** `unsafe` 块
都带 `// SAFETY:` 前置条件说明。取舍登记为 `tasks/TASK-017-*.md` §5 的 **DRIFT-017-1**。

TASK-018 新增的 `src/input/win32.rs` / `src/coordinates/win32.rs` 遵循同一条纪律（逐块 `// SAFETY:`），
并且**把纯逻辑留在三平台编译的 `mod.rs`** —— 因此 ADR-0045 的两条非宿主 `--target` clippy
（`x86_64-unknown-linux-gnu` / `aarch64-apple-darwin`）也覆盖得到这两个域。

## 相关

架构 v2 §13.1.1 / §13.2 / §6.2 / §6.3 / §6.9 / §7.3 / §3.2；**ADR-0022**（Windows 目标身份与
selector 稳定性）、**ADR-0024**（`windows` crate 与 feature 名：UI Automation 在
`Win32_UI_Accessibility`，**不是** `Win32_UI_UIAutomation`）、ADR-0019 N1（负向验证）、
`docs/spec/naming.md` §7、`docs/memory/apps/notepad.md`、`docs/memory/win32-input-research.md`、
`docs/DEPENDENCIES.md`（`windows` 行）。
