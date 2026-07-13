# C to Rust Skill 实现方法与优势说明

## 1. 背景与目标

这个仓库中的 `c-to-rust-migration` skill 面向 C 项目到 Rust 项目的工程化迁移。它并不把 C 代码视为一次性文本翻译任务，而是把迁移拆成“扫描、生成、翻译、编译修复、测试迁移、报告沉淀”的闭环流程。

它的核心目标有四个：

- 将任意可配置的 C 项目路径转换成可构建的 Rust crate。
- 保留 C 项目的公开 API、状态码、测试语义和可观察行为。
- 优先生成安全 Rust，仅在 FFI 或原始指针兼容边界使用少量 `unsafe`。
- 让小上下文 agent 也能通过持久化状态文件接力完成迁移，而不依赖长对话记忆。

## 2. 目录结构

主要实现位于 `work/` 目录：

- `work/skills/c-to-rust-migration/SKILL.md`：skill 的入口说明，定义迁移工作流、上下文纪律和 `unsafe` 策略。
- `work/skills/c-to-rust-migration/references/`：按需加载的参考规则，包括 C 特性映射、Rust 实现模式、编译错误修复和测试迁移。
- `work/c_to_rust_migrator/`：确定性的 Rust CLI 工具，负责扫描 C 项目、生成 Rust 工程、生成测试、运行验证并输出报告。
- `work/agents/`：多 agent 分工说明，包含 scanner、translator、build-fixer、test-migrator 和 orchestrator。
- `work/run.sh`：统一入口脚本，通过环境变量指定输入 C 项目和输出 Rust 项目。
- `work/state/`：运行后生成的持久化状态目录，用来保存源码索引和迁移笔记。
- `output/`：运行后生成的评估报告、问题摘要、日志和评分 JSON。

## 3. 整体转换流程

skill 在 `SKILL.md` 中规定了固定流程：

1. 运行确定性扫描与生成工具：`sh work/run.sh`。
2. 读取 `work/state/source-index.json` 和 `work/state/translation-notes.md`。
3. 按 C 源文件或头文件集群逐步翻译。
4. 运行 `cargo build --manifest-path <output>/Cargo.toml`。
5. 按编译错误分组修复。
6. 迁移 C 测试并运行 `cargo test --manifest-path <output>/Cargo.toml`。
7. 更新 `output/output.md` 和 `output/issues/00-summary.md`。

这个流程的关键点是“先形成可编译 Rust 外壳，再逐步替换内部行为”。它避免 agent 一开始就陷入庞大的 C 代码细节，也避免生成一大段无法构建、无法验证的 Rust。

## 4. 确定性 migrator 的实现

`work/c_to_rust_migrator` 是该 skill 的自动化底座。它使用 Rust 标准库实现，无额外运行时依赖，主要完成以下工作。

### 4.1 参数与入口

`src/main.rs` 读取 CLI 参数，并调用库函数：

- `--input <c-project>` 指定 C 项目目录。
- `--output <rust-project>` 指定生成的 Rust 工程目录。

`work/run.sh` 提供默认路径，同时支持环境变量覆盖：

- `C_PROJECT_INPUT` 或 `FLASHDB_INPUT`
- `RUST_PROJECT_OUTPUT` 或 `FLASHDB_OUTPUT`

因此它不会把项目名写死在 skill 中，可以迁移不同 C 项目。

### 4.2 C 项目扫描

`scan_project` 会递归枚举 `.c` 和 `.h` 文件，并按路径形态将文件分为：

- source：普通 C 源文件。
- header：头文件。
- test：测试文件。

扫描器会提取轻量级信息：

- `#define` 宏名和可解析的数值常量。
- `typedef struct` 和 `struct` 类型。
- 函数定义与函数签名。
- 测试函数名。
- 测试中的 API、断言和字符串字面量。

这些信息会写入 `work/state/source-index.json` 和 `work/state/translation-notes.md`，成为后续 agent 的持久上下文。

### 4.3 C 特性到 Rust 的映射

skill 的 `references/c-feature-map.md` 定义了常用映射规则：

- 头文件映射为 Rust module 和显式 `pub` 导出。
- `#define` 常量映射为 `pub const`。
- 函数式宏在可行时映射为小函数。
- `typedef struct` 映射为 Rust `struct`，不透明结构体使用私有字段。
- C 错误码映射为 Rust enum，并在需要兼容数值时提供 `as_c_int()`。
- 输出参数映射为 `Result<T, Error>` 或 tuple。
- nullable pointer 映射为 `Option<&T>`、`Option<&mut T>` 或边界处的 `Option<NonNull<T>>`。
- buffer + length 映射为 slice、`Vec<u8>` 或固定数组。
- 全局可变状态改为由 owner struct 管理，并通过可变引用传递。

这些规则让转换结果更接近 Rust 的所有权模型，而不是机械复制 C 的指针风格。

### 4.4 生成 Rust crate

`write_generated_project` 会生成完整 Rust 工程：

- `Cargo.toml`
- `src/lib.rs`
- `src/runtime.rs`
- `src/ffi.rs`
- `src/generated/mod.rs`
- `src/generated/constants.rs`
- `src/generated/types.rs`
- 每个 C 源/头文件对应的 `src/generated/*.rs`
- `tests/translated_semantics.rs`
- `benches/translated_benchmark.rs`

生成的 crate 同时声明：

- `staticlib`：便于模拟 C ABI 兼容输出。
- `rlib`：便于 Rust 测试和内部调用。

`src/generated/` 保留源文件映射，方便后续人工或 agent 定点替换某个 C 文件对应的 Rust 模块。

### 4.5 Runtime 行为模型

生成的 `runtime.rs` 提供一组安全 Rust 行为核心：

- `CStatus`：统一表达 C 风格状态码。
- `KeyValueStore`：使用 `BTreeMap<String, Vec<u8>>` 表示确定性 key/value 行为。
- `RingLog<T>`：使用 `VecDeque<T>` 表示有容量限制的追加日志。
- `ByteStore`：使用 `Vec<u8>` 表示字节存储。

这不是对所有 C 内部布局的逐字节复刻，而是先建立“可观察行为”等价的 Rust 模型。对于 FlashDB 这类嵌入式存储库，这种策略尤其重要：测试通常更关心 set/get/delete、append/query/status/clean、持久化和边界行为，而不是第一阶段就要求完全复制底层 flash sector 格式。

### 4.6 FFI 兼容层

`generated_ffi_rs` 根据扫描到的 C 函数签名生成 `extern "C"` 函数，并保留 `#[no_mangle]`。它还会识别常见 API 模式：

- key/value：set、get、delete、iterator。
- blob：make、read、set_blob、get_blob。
- log：append、query_count、set_status、clean、time callback。

当函数命中这些模式时，生成器会把 C ABI 函数委派到安全 Rust helper；无法识别时，则返回类型对应的默认值，保证工程先可构建，再由 translator 逐步补齐语义。

### 4.7 常量、类型与模块映射

生成器会把数值宏写入 `src/generated/constants.rs`。如果同名宏出现多次，会使用变体名保留不同取值，避免直接覆盖信息。

`typedef struct` 会生成 `#[repr(C)]` 的不透明 Rust 类型，既保留 C ABI 布局意图，又避免在缺少字段信息时伪造不可靠结构。

每个 C 源文件或头文件都会生成一个 source-map module，注释中保留原路径，方便后续逐文件替换。

### 4.8 测试迁移与验证

生成器会创建 `tests/translated_semantics.rs`，包含：

- C 风格状态码测试。
- key/value 行为测试。
- ring log 容量语义测试。
- byte store 字节往返测试。
- 从 C 测试中提取出的测试名。
- 从 C 测试中观察到的 API、断言和字面量。
- 针对 key/value、blob、log FFI 模式的生命周期测试。

`references/test-migration.md` 要求迁移 C 测试时保留 setup、action、assertion、teardown 的语义，不因为当前实现不支持某个边界就删除测试。

### 4.9 编译错误修复闭环

`references/error-repair.md` 定义了编译修复流程：

1. 运行 `cargo build`。
2. 将第一组编译错误写入 `work/state/build-errors.log`。
3. 只打开编译器点名的 Rust 文件和对应 C 文件。
4. 判断错误类型：模块、可见性、所有权、生命周期、类型、trait derive、测试 API 缺失等。
5. 修复最小范围。
6. 重新构建。
7. 把修改记录到 `translation-notes.md`。

这让修复过程可追踪、可恢复，也降低了 agent 在大项目中误改无关代码的概率。

## 5. 多 Agent 分工

`work/agents/` 将迁移任务拆成多个角色：

- scanner：只负责刷新源码清单，不翻译、不修改原 C 项目。
- translator：一次只翻译一个 source/header cluster，优先安全 Rust。
- build-fixer：一次只修复一组编译错误，不删除测试换取通过。
- test-migrator：把 C 测试场景迁移成 Rust integration tests。
- orchestrator：协调整体流程，以 `work/state/` 作为持久上下文边界。

这种设计适合小上下文模型或多轮迁移任务。每个 agent 只需要读取当前任务相关文件，状态沉淀在磁盘上，而不是藏在对话历史里。

## 6. 输出与评分信息

运行完成后会生成：

- `output/output.md`：输入路径、输出路径、转换文件数量、测试文件数量、验证状态和 unsafe 比例。
- `output/issues/00-summary.md`：构建或测试失败时的摘要。
- `output/logs/local-verification.log`：本地验证日志。
- `output/score.json`：面向评测系统的结构化结果，包括工程类型、构建状态、测试一致性、benchmark 信息和 unsafe ratio。

这使迁移结果不仅有代码，还有可检查、可追溯的交付材料。

## 7. 这个 Skill 的主要优点

### 7.1 行为优先，而不是机械翻译

传统 C 到 Rust 转换容易生成大量指针、生命周期和 `unsafe` 代码，虽然看起来贴近 C，但很难维护。这个 skill 把“公开行为”和“测试语义”放在第一位，先让 Rust 工程可构建、可测试，再逐步补齐细节。

### 7.2 对小上下文 Agent 友好

迁移状态写入 `work/state/`，包括源码索引、符号信息和迁移笔记。即使对话上下文丢失，agent 也能从文件恢复工作，不需要重新理解整个项目。

### 7.3 可配置、项目无关

输入和输出路径都通过参数或环境变量配置。扫描逻辑不依赖固定项目名，因此可以用于 FlashDB，也可以迁移其他 C 项目。

### 7.4 编译与测试形成闭环

skill 明确要求 `cargo build` 和 `cargo test`，并按错误分组修复。它不是“生成完就结束”，而是把构建失败和测试失败纳入正常迁移流程。

### 7.5 更低的 unsafe 风险

策略上要求从安全 Rust 开始，只在 FFI 或原始指针兼容边界使用 `unsafe`，并将总体 unsafe 使用控制在 10% 以下。这比直接机械翻译 C 指针更容易获得可维护、安全的 Rust 代码。

### 7.6 保留 C ABI 与 Rust API 两条路径

生成 crate 同时支持 `staticlib` 和 `rlib`。一方面可以通过 `extern "C"` 暴露原 C 风格符号，另一方面可以用 Rust integration tests 直接验证内部行为。

### 7.7 适合嵌入式存储类项目

对于 key/value、blob、append-only log、time-indexed record、flash/file-backed persistence 这类项目，skill 支持先构建行为模型，再根据测试需要逐步恢复底层布局。这能显著降低第一阶段迁移难度。

### 7.8 交付物完整

除了 Rust 代码，工具还输出报告、日志、评分 JSON、benchmark harness 和测试文件。对竞赛评测、代码审查和后续维护都更友好。

## 8. 适用边界

这个 skill 的第一阶段目标是生成可构建、可测试、行为接近的 Rust 工程。对于以下场景，仍需要后续 translator 持续补齐：

- 测试要求与 C 完全一致的二进制磁盘或 flash 布局。
- 大量依赖预处理器条件编译的宏系统。
- 高度复杂的函数指针、回调和侵入式数据结构。
- 必须严格复现未定义行为或平台相关行为的 C 代码。
- 需要和现有 C ABI 做生产级双向链接兼容的库。

因此，它更像一个“工程化迁移框架”，而不是一次性全自动完美转换器。它把最难的不确定部分拆成可验证的小步骤，并给 agent 明确的修复和测试路径。

## 9. 总结

`c-to-rust-migration` skill 的价值在于把 C 到 Rust 转换变成一个可执行、可恢复、可验证的工程流程。确定性 migrator 负责搭建 Rust 项目、生成 API 骨架、测试和报告；skill 参考文档负责约束 C 特性映射、Rust 实现风格、编译修复和测试迁移；多 agent 文档负责让复杂迁移可以分工推进。

它的最大优点不是“自动翻译所有代码”，而是让迁移过程始终围绕构建结果、测试结果和可观察行为前进。对于 FlashDB 这类嵌入式持久化库，这种渐进式、行为优先、低 unsafe 的方法，比一次性机械翻译更稳、更容易调试，也更适合作为团队复用的 C to Rust 迁移 skill。
