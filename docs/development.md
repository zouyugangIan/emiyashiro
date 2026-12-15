# 开发与关卡维护

[游戏设计与操作](../README.md) · [角色动画与素材](animation-system.md)

## 本地开发

项目使用 Rust 2024、Bevy 0.19 和 bevy_ecs_ldtk 0.15。工具链见 [rust-toolchain.toml](../rust-toolchain.toml)，依赖与功能开关见 [Cargo.toml](../Cargo.toml)。以下命令均在仓库根目录运行。

```bash
cargo run --bin client
```

客户端默认启用 `client`。资源不在默认位置时，可用 `EMIYASHIRO_ASSET_DIR` 指向 assets 目录。VS Code 的 [调试配置](../.vscode/launch.json) 与命令行共用 Cargo 的 dev 配置和 `target/debug/`。架构统计可用 `cargo run --bin architecture_metrics`。

## 风之浮城

[LDtk 地图](../assets/levels/sky_city_of_winds.ldtk) 可用 LDtk 1.5.3 打开。地图为 384 × 48 格，每格 32 px，共 12,288 × 1,536 px。客户端读取单张、零偏移地图。

### 编辑与验证

先修改 [生成脚本](../scripts/generate_sky_city_ldtk.py)。主路在 `MAIN_ISLANDS`，坑底救援路线在 `recovery_routes()`。**重新生成会覆盖 LDtk 文件**，只检查现有地图时跳过第一行。

```bash
python3 scripts/generate_sky_city_ldtk.py
python3 scripts/generate_sky_city_ldtk.py --check
cargo test --lib sky_level_tests
```

`--check` 比较生成结果与仓库文件。[关卡测试](../src/tests/sky_level_tests.rs) 另行验证双向跳跃、下穿、抓边、风井、复活、战斗门与读档。改动地形后还要实际试玩上下两条路线，确认镜头内能看到下一处落点。

| 层 | 编辑约定 |
| --- | --- |
| Gameplay | 1 个起点、5 个检查点、33 个抓边点、32 个敌人出生点、3 对战斗门和 1 个终点。每对门与所属敌人共用 `arena` 编号。 |
| Collision | 1、2 为平台，3 为荆棘，4 为气流。每排外露且连续的顶边合并为一个单向碰撞面，拱桥或阳台精灵与碰撞面共用顶边。 |
| Decor、TerrainTiles | 仅供编辑器预览。运行时地形、灯、风向箭头和守卫素材位于 `assets/images/levels/`。 |

### 路线与战斗约束

- 12 段浮岛之间有 11 处缺口，主路最大间距和高差均为 96 px。支路设有 31 组高台和 6 处风井。长按跳跃可上 128 px 高台。离边起跳宽限 90 ms，落地前输入缓冲 150 ms。
- 每处缺口的救援底板低于较低一侧路面 160 px，中间踏板比底板高 96 px。主路与救援底板不可下穿。上层路线经过检查点横坐标也能激活灯，回头不会降低进度。
- 地面敌人的出生点必须对齐平台顶面。战斗场内仍有待生成的敌人或存活敌人时，门保持关闭。若清场后门仍未开，先检查出生点高度及 `arena` 编号。复活到场外会重新开门，回场后继续战斗。
- 浮城用 `windheart.png` 等比铺满视口，随镜头缓慢移动。通用场景的视差背景初始化会跳过浮城。更换远景时同步核对 `follow_sky_vista` 的源图尺寸。音效和音乐由 [资源路径表](../src/asset_paths.rs) 指向 `assets/sounds/` 下的 OGG。

### 扩展到六关

当前 [关卡组件](../src/components/level.rs) 固定了地图路径、边界和起点，[运行系统](../src/systems/sky_level.rs) 固定加载浮城远景，并检查 3 号战斗场与终点灯。下一步把这些值移入每关配置，先用海岸和浮城验证切关。切关时清理旧地图实体与战斗状态，存档按关卡标识和检查点恢复。回归时检查同编号战斗场不会跨关继承，旧存档仍能进入浮城。

## 联机与存档

以下配置供本机联调，使用 [Compose](../docker-compose.yml) 中的开发账号。启动容器并等待 PostgreSQL 就绪后启动服务端，再在其他终端运行客户端。

```bash
docker compose up -d
export DATABASE_URL="postgresql://username:password@127.0.0.1:5432/shirou_runner"
export REDIS_URL="redis://127.0.0.1:6379/"
export RABBITMQ_URL="amqp://guest:guest@127.0.0.1:5672/%2f"
cargo run --bin server --no-default-features --features server
```

- **连接。** 服务端启动时读取必填的 `DATABASE_URL` 并执行 [SQLx 迁移](../migrations)，随后监听 `ws://127.0.0.1:8080`。遇到连接拒绝，先查服务端启动日志和 `docker compose ps`。数据库可用 `psql "$DATABASE_URL"` 验证。
- **同步。** 服务端固定更新 60 Hz。用两个客户端验证 `Welcome`、全量及增量快照、远端移动与重连。客户端默认插值 100 ms、心跳间隔 5 秒、重连间隔 2 秒。输入状态、跳跃和攻击事件、会话恢复及快照字段见 [协议定义](../src/protocol.rs)。
- **位置。** Redis 约每 100 ms 批量写入 `player:{id}:pos`，值为 `x,y,vx,vy`。用 `redis-cli ping` 检查连接，`redis-cli GET player:9999:pos` 检查服务端 Bot。
- **存档。** 本地文件使用同目录原子替换。服务端的 [存档消费者](../src/database/worker.rs) 从 RabbitMQ 的 `q_save_game` 读取任务并写入 PostgreSQL。可在 [本地管理页](http://localhost:15672) 查看队列，结合 `docker compose logs rabbitmq postgres` 排查积压。队列为空时仍需核对数据库记录。

## 提交前检查

与 [Rust CI](../.github/workflows/rust-ci.yml) 保持一致。

```bash
cargo fmt --check
cargo check
cargo check --all-features --future-incompat-report
cargo clippy --lib --all-features -- -D warnings
cargo test --lib --all-features
```

<details>
<summary>浮城远景的原始生成记录</summary>

`assets/images/levels/windheart.png` 使用内置 imagegen 生成。原始提示词如下。

> Original 2D side-scrolling action game parallax background, extra-wide 2.5:1 panorama. A suspended, deserted cathedral city high above a sea of luminous turquoise fog at blue hour. Wind-bent cypresses, ancient needle spires, open pointed tracery, threadlike hanging chains and tiny scattered amber lamps on floating islets. Many layers of soft blue-green silhouettes receding into blue-white moonlit mist. Hand-inked and hand-painted dark fairytale with elegant sweeping shapes and delicate broken outlines, deep petrol and indigo tones. Distant scenery only. Keep middle to lower third a quiet, airy band of mid-light teal mist for legibility behind dark gameplay. Deeper blue at the bottom. Asymmetric skyline spanning the width; pale diffuse moonlight above. No foreground, floor, walkable ledges, HUD, characters, lettering or borders. Full bleed landscape artwork.

</details>
