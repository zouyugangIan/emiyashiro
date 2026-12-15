# 开发与关卡维护

[游戏设计与操作](../README.md) · [角色动画与素材](animation-system.md)

## 本地开发

项目使用 Rust 2024、Bevy 0.19 和 bevy_ecs_ldtk 0.15。工具链见 [rust-toolchain.toml](../rust-toolchain.toml)，依赖与功能开关见 [Cargo.toml](../Cargo.toml)。以下命令均在仓库根目录运行。

```bash
cargo run --bin client
```

客户端默认启用 `client`。资源不在默认位置时，可用 `EMIYASHIRO_ASSET_DIR` 指向 assets 目录。VS Code 的 [调试配置](../.vscode/launch.json) 与命令行共用 Cargo 的 dev 配置和 `target/debug/`。架构统计可用 `cargo run --bin architecture_metrics`。

## 单关预览

[六关布点与检查脚本](../scripts/campaign.py) 复用[浮城生成器](../scripts/generate_sky_city_ldtk.py)的实体定义和碰撞层。六张图都用 384 × 48 格，每格 32 px。脚本从左下角计数，导出时转换为 LDtk 的左上角原点。下表的列号从 0 开始，范围包含两端。第 4 关沿用现有成图，其余五关是用于验证路线的灰盒。

| 地图 | 练习与变化 | 第三战斗场及复活点 | 首轮试玩要验证的事 |
| --- | --- | --- | --- |
| [黄昏海岸](../assets/levels/dusk_coast.ldtk) | 28–29 短缺口，59–61 长缺口，91–93 重复长跳，第 100 列有守卫 | 350–375，灯 344 | 等待接敌和空中抢攻都能过桥。从第一个窄坑落下也能回到两岸。 |
| [潮汐泵站](../assets/levels/tidal_station.ldtk) | 12–39 练下穿，60–73 首次出现上层荆棘 | 350–375，灯 344 | 下穿后可避开上层危险，354–369 的栈道两端都有回到上层的空间。 |
| [赤岩峡谷](../assets/levels/red_canyon.ldtk) | 前四处缺口逐级上升，91–96 可上高台，142–218 转为下坡 | 350–375，灯 344 | 松手后能经救援踏板返回。关底两座高台之间的地面要能安全站立。 |
| [风之浮城](../assets/levels/sky_city_of_winds.ldtk) | 164、192 两道风井接高空路线，351 有入场风井 | 354–382，灯 360 在场内 | 现状先测乘风和开门。制作专属战前需将末灯移到门外，在场内补两道可交替使用的风井。 |
| [月夜都市](../assets/levels/moon_city.ldtk) | 11–39 屋顶分层，184–201 可从下方绕过荆棘 | 350–375，灯 344 | 关底可从两侧短台下穿，在中央重新起跳。确认高台边缘不会挡住对手预警。 |
| [倒悬港湾](../assets/levels/inverted_harbor.ldtk) | 前 126 列主路与首关相同，新增上层倒影和第 63 列风井 | 350–375，灯 345 | 沿首关路线和上层倒影各走一次，验证风井能将玩家送回高处，双敌不会堵死换层口。 |

在 Linux 下构建一次客户端，之后把末尾的数字换成 1–6 即可单独预览。自定义构建目录可追加 `--client /path/to/client`。

```bash
cargo build --bin client
python3 scripts/campaign.py --play 1
```

脚本为本次进程创建临时工作目录，用 `EMIYASHIRO_ASSET_DIR` 将所选地图和远景映射到客户端原有路径。退出后临时存档随目录清理。界面仍显示浮城名称，平台、敌人和门沿用浮城素材。五张灰盒图的关底用普通敌人验证单敌或双敌站位，荆棘暂代周期机关。默认客户端仍加载浮城。

### 改图与验收

修改 `PLANS` 后运行第一行重新生成五张灰盒图。直接在 LDtk 里试改的内容须先回填到脚本，避免被覆盖。只核对仓库状态时执行后两行。

```bash
python3 scripts/campaign.py --write
python3 scripts/campaign.py --check
python3 scripts/generate_sky_city_ldtk.py --check
```

- **自动检查。** 核对生成结果、远景 PNG 尺寸、主路高差与跨度、救援踏板、抓边方向、上下层覆盖、风井连续性、出生点、门与敌人编号、末灯与终点顺序。新图主路缺口为 2–3 格，每个坑有救援底板和踏板。
- **实机检查。** 在 960 × 540 和 1920 × 1024 下分别检查起跳前的落点、敌人出手和门边视野。两条路线各跑一遍，每处缺口双向试跳并主动跌落一次。三座战斗场分别验证进场关门、清场开门、阵亡复活、回头重进和终点判定。静态检查无法验证手感、镜头或战斗时序。
- **专属战调试目标。** 先按 60 Hz 试调。第一次出招给 36 帧可见预警，落点锁定后停止追踪，收势至少留 30 帧。双敌共用一次主攻机会，辅助方只封一层，始终保留一条可达退路。终关影子延迟先试 42 帧，重试时清除未触发的影子、虫巢和封印。这些数值待实测，尚未接入战斗系统。

### 漫画场景与素材交接

远景以浮城的断续墨线和水粉云层统一画风，建筑细节集中在上半部。下半部留出低对比雾带，让深色角色、站立顶边和预警读得清。用[三联参考图](../assets/levels/mapBackground.png)核对海岸、峡谷和都市的色调。终关先定倒悬构图，再据此回画首关。

| 场景 | 已有远景 | 后续前景和机关素材 |
| --- | --- | --- |
| 海岸 | [朱橙晚霞、白灯塔与断桥](../assets/images/levels/dusk_coast.png) | 防波堤、桥面断口、浪花起跳提示 |
| 泵站 | [铜色涡轮、蓝绿水汽](../assets/images/levels/tidal_station.png) | 镂空检修道、排气口、预热与喷发两套形态 |
| 峡谷 | [砂岩拱门、钴蓝天空](../assets/images/levels/red_canyon.png) | 断层岩棚、抓边裂纹、落点环 |
| 浮城 | [青雾与尖塔](../assets/images/levels/windheart.png) | 复用拱桥和阳台，补风井封闭与解封状态 |
| 都市 | [冷月、红塔与楼群](../assets/images/levels/moon_city.png) | 屋顶边梁、广告架、追击方向提示 |
| 港湾 | [倒悬灯塔与墨色潮痕](../assets/images/levels/inverted_harbor.png) | 复用首关断口轮廓，补实线倒影顶边、延迟残影和连接纹路 |

制作前景时按现有渲染尺寸对齐。主桥以 128 × 126 px 为一段，短台以 96 × 28 px 为一段，拼接时顶边贴齐碰撞面。抓边用青色短杠，检查点用琥珀灯，危险区用收束轮廓配合声音提示。关闭颜色和震屏后仍应能判断起跳时机。角色的脚底、帧格与图集检查沿用[动画规范](animation-system.md)。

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

### 正式串关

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

<details>
<summary>五张新远景的原始生成记录</summary>

使用内置 imagegen，成图保存在 `assets/images/levels/`。海岸参考 `inverted_harbor.png`，其余四张参考 `windheart.png`。第 1、2、3、5 关使用以下共用开头，后接一个空格和对应的场景描述。

> Original 2D side-scrolling action game distant parallax background, one ultra-wide 2.5:1 panoramic illustration, full bleed. Premium Japanese fantasy manga background art for a modern hand-drawn game. Match the reference's delicate broken ink contours, painterly gouache clouds, layered atmospheric silhouettes and scattered pinlights, using the new location and palette below. Strict side view. Place distinctive architecture and detail mainly in the upper half, allow a broad quiet luminous mid-value atmospheric band across the entire lower middle behind dark playable silhouettes, fading darker at bottom. No foreground objects, floors, playable ledges, characters, text, borders, logos, panels or HUD.

**`dusk_coast.png`**

> Create the ordinary, UPRIGHT, sunset version of the inverted harbor in the reference. A coastal Japanese port at sunset. A slender white lighthouse with a double crown on a rocky headland in the left third, a ruined suspension bridge with two split needle pylons and gracefully broken cables curving down from the right. Tiny town, distant indigo mountains, flaming vermilion clouds, peach and lavender sea mist, long horizontal strokes on the calm water. Nostalgic last light. Everything is upright with sky above, sea below.

**`tidal_station.png`**

> Inside a cathedral-sized tidal pumping station filled with opalescent blue steam. Huge antique circular turbine with concentric copper vanes high to the right, rows of receding weathered teal sluice gates, curved conduits suspended overhead to left, thin ochre shafts of sunset through clerestory windows. Deep marine greens, copper verdigris, ice blue vapor above an underground reservoir. Mysterious, immense.

**`red_canyon.png`**

> A blazing terracotta canyon in a sunlit otherworld. A colossal natural sandstone arch with a thin golden ring suspended in the sky through the arch on the left, eroded flat topped mesas to the right and distant slender rock needles dissolving into luminous apricot dust. Dramatic sweeping white cumulus in a cobalt sky, russet cliff strata, pale gold haze. Vast vertical drop, exhilarating freedom.

**`moon_city.png`**

> A modern Japanese waterfront metropolis high above the river at midnight. Full silver moon high on the right and a single vermilion lattice broadcast tower on the left flanked by ranks of sleek skyscrapers, a distant arched bridge. Sparse fine amber lights. Sweeping violet clouds and pearly periwinkle luminous fog swallowing the lower stories. Restrained blue-violet and indigo, silver, vermilion accents. Solitary, tense stillness.

**`inverted_harbor.png`** 单独使用以下完整提示词。

> Original 2D side-scrolling action game distant parallax background, one ultra-wide 2.5:1 panoramic illustration, full bleed. Premium Japanese fantasy manga background art for a modern hand-drawn game. Match the reference's delicate broken ink contours, painterly gouache clouds, layered atmospheric silhouettes and scattered pinlights. The last level: the inverted harbor. A Japanese coastal port at midnight seen from INSIDE a dream beneath the sea. High across the TOP swims a shimmering reflective water ceiling from which an entire harbor hangs UPSIDE DOWN. A luminous white double-crowned lighthouse points DOWNWARD on the upper left, tiny inverted town lights, upside-down ruined suspension bridge with two split needle pylons pointing DOWN and gracefully broken cables on the upper right. A few dark crimson ribbons of ink dissolve into the sky like sea smoke. Moon silver, black cherry, indigo and pale glowing mauve mist. Strict side view. Keep the lower half quiet and luminous with deep violet at bottom. No foreground objects, floors, playable ledges, characters, text, borders, logos, panels or HUD.

</details>
