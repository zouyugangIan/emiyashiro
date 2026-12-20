# 开发与关卡维护

[游戏设计与操作](../README.md) · [角色动画与素材](animation-system.md)

## 本地开发

项目使用 Rust 2024、Bevy 0.19 和 bevy_ecs_ldtk 0.15。工具链见 [rust-toolchain.toml](../rust-toolchain.toml)，依赖与功能开关见 [Cargo.toml](../Cargo.toml)。以下命令均在仓库根目录运行。

```bash
cargo run --bin client
```

客户端默认启用 `client`。资源不在默认位置时，可用 `EMIYASHIRO_ASSET_DIR` 指向 assets 目录。VS Code 的 [调试配置](../.vscode/launch.json) 与命令行共用 Cargo 的 dev 配置和 `target/debug/`。架构统计可用 `cargo run --bin architecture_metrics`。

## Web 发布包

在 Linux x86_64 下运行 `bash scripts/build-cloudflare.sh` 生成 `dist/`。脚本会将素材目录按内容命名，同步更新 HTML 预加载路径，并生成 Cloudflare 的 `_headers` 缓存规则。发布时使用完整的 `dist/`，修改素材后重新构建。直接运行 `trunk serve` 仍然使用原来的 `assets/` 路径。

在浏览器的网络面板清空缓存后刷新。进入菜单时应只加载当前角色的移动图集，开始游戏或读档后再加载对应角色的战斗图集。项目未使用 `.meta` 文件，Web 端已关闭其探测。检查 1280×720 和 3840×2160 下的相同出生点，角色、桥面与检查灯应保持相同的画面占比。

## 单关预览

[六关布点与检查脚本](../scripts/campaign.py) 复用[浮城生成器](../scripts/generate_sky_city_ldtk.py)的实体定义和碰撞层。六张图都用 1,152 × 48 格，每格 32 px。脚本从左下角计数，导出时转换为 LDtk 的左上角原点。下表的列号从 0 开始，范围包含两端。第 4 关的布点保存在浮城生成器中，其余五关使用 `PLANS`。`expand_route` 在原第 350 列前插入四段各 192 格的路线。战斗场顺序为 1、2、4、5、6、7、3，关底保留编号 3 以兼容存档。

| 地图 | 练习与变化 | 关底战斗场及复活点 | 试玩检查项 |
| --- | --- | --- | --- |
| [黄昏海岸](../assets/levels/dusk_coast.ldtk) | 28–29 短缺口，59–61 长缺口，91–93 重复长跳，第 100 列有守卫 | 1118–1143，灯 1112 | 等待接敌和空中抢攻都能过桥。从第一个窄坑落下也能回到两岸。 |
| [潮汐泵站](../assets/levels/tidal_station.ldtk) | 12–39 练下穿，第 70 列首次出现周期排气口 | 1118–1143，灯 1112 | 下穿后可避开上层危险，1122–1137 的栈道两端都有回到上层的空间。 |
| [赤岩峡谷](../assets/levels/red_canyon.ldtk) | 前四处缺口逐级上升，91–96 可上高台，142–218 转为下坡 | 1118–1143，灯 1112 | 松手后能经救援踏板返回。关底两座高台之间的地面要能安全站立。 |
| [风之浮城](../assets/levels/sky_city_of_winds.ldtk) | 164、192 两道风井接高空路线，1119 有入场风井 | 1122–1144，灯 1116 | 1124、1140 两道风井交替封闭。确认可乘风到达第 1130 列的风印，破印后两道风井都可使用。 |
| [月夜都市](../assets/levels/moon_city.ldtk) | 11–39 屋顶分层，184–201 可从下方绕过荆棘 | 1118–1143，灯 1112 | 关底可从两侧短台下穿，在中央重新起跳。确认高台边缘不会挡住对手预警。 |
| [倒悬港湾](../assets/levels/inverted_harbor.ldtk) | 前 126 列主路与首关相同，新增上层倒影和第 63 列风井 | 1118–1143，灯 1113 | 沿首关路线和上层倒影各走一次，验证风井能将玩家送回高处，倒影与回流之间留有换层时间。 |

在 Linux 下构建一次客户端，之后把末尾的数字换成 1–6 即可单独预览。自定义构建目录可追加 `--client /path/to/client`。

```bash
cargo build --bin client
python3 scripts/campaign.py --play 1
```

脚本在临时工作目录中启动同一个客户端，用 `EMIYASHIRO_STAGE` 预选关卡，用 `EMIYASHIRO_ASSET_DIR` 读取原始资源。点击 `Start Game` 后即可试玩，也可以从该关继续串关。退出后临时存档随目录清理。只设置 `EMIYASHIRO_STAGE` 仍使用常规用户数据目录。

### 改图与验收

`python3 scripts/campaign.py --write` 会重建全部六张地图。直接在 LDtk 里试改的内容须先回填到脚本，避免被覆盖。只检查仓库内容时运行以下命令。

```bash
python3 scripts/campaign.py --check
cargo test --lib sky_level_tests
cargo test --lib campaign_tests
cargo test --lib systems::boss
```

- **地图检查。** Python 对比六张地图的生成结果和远景 PNG 尺寸。五张 `PLANS` 地图还检查主路、救援踏板、抓边方向、风井、门和出生点。Rust 用实际移动与碰撞系统验证六关的 171 处主路缺口，包括双向跳跃和从坑底返回较低岸。另有移动测试覆盖 36 座多层战斗场的攀升、折返和下穿。
- **战斗检查。** [关底测试](../src/systems/boss/tests.rs) 覆盖预警、收势、换层、风井和倒影时序。[主线测试](../src/tests/campaign_tests.rs) 读取实际 LDtk 数据，验证门、破防、重试、读档和结算。集成测试会直接投递伤害事件，攻击距离和操作手感仍需要实机检查。
- **实机检查。** 在 960 × 540 和 1920 × 1024 下各走一次上下路线，确认起跳时能看到落点、关门后能看到预警。分别验证阵亡、暂停、回头重进、从暂停菜单加载另一关、通关后继续和终关返回菜单。

### 关底战与机关

[关卡表](../src/components/campaign.rs) 管理顺序、稳定存档名、地图、远景、提示和配色。每关的 `arena = 3` 使用一个非 `Slime` 出生点作为主敌。第 2、4、6 关另有一个 `Slime` 出生点作为辅助目标。普通敌人按距离生成，关底敌人在进门后生成，保留 LDtk 布点供重试使用。

[关底系统](../src/systems/boss.rs) 每秒推进 60 步。一次攻击先锁定区域，再预警、命中、收势。首击至少预警 36 步，每击最多造成一次伤害。降到半血后的下一轮变招。海岸收势由 78 步缩至 58 步，其余五关为 100 步。双目标共用一条攻击时间线，辅助目标存活时本体受保护。终关倒影沿用前一击的判定区域，两次生效时间相隔 42 步。[泵站排气口](../src/systems/hazards.rs) 每 180 步循环一次，依次休眠 96 步、预热 36 步、喷发 48 步。暂停期间这些计时停止。

[首领原画与定位](../src/systems/boss/artwork.rs) 按姿势记录独立裁切矩形、水平中心和基线，首关保留[专用动作](../src/systems/boss/coast.rs)。每位首领各有六姿势。三个辅助目标在 [wards.png](../assets/images/bosses/wards.png) 中从左至右为虫巢、风印和连接点。默认配置下，六关本体生命值依次为 112、98、108、112、126、140，辅助目标分别为 12、12、14。地图只设置倍率，基础生命值见 [gameplay_tuning.ron](../assets/config/gameplay_tuning.ron)。

### 普通怪物

[图鉴与攻击参数](../src/systems/enemy/bestiary.rs) 供关卡布点和随机刷怪共用。[图集](../assets/images/levels/bestiary.png) 每行两张巡逻姿势、一张预备姿势、一张攻击姿势。裁切坐标依次为左、上、右、下、原点横坐标、纵坐标。地面角色原点取脚底，飞行角色取躯干。

| LDtk 类型 | 外形 | 接敌与反制 |
| --- | --- | --- |
| `Slime` | 甲虫 | 沿平台往返，近距离锁向突进，预警时可打断 |
| `Familiar` | 飞蛾 | 悬停后锁定弹道。4–7 号战斗场依关卡使用单发、双发、宽三向、三向、窄三向和四向弹，预警和发射共用角度 |
| `HeroicSpirit` | 盾卫 | 追踪玩家，蓄力后沿地面冲锋，收势时可近身 |

[生成器](../scripts/generate_sky_city_ldtk.py) 中的 `FORMATIONS` 按通关顺序配置六场普通战。每组字符依次对应底层、中廊、顶层和可选的第一处短台，`B` 为甲虫，`M` 为飞蛾，`G` 为盾卫，`-` 留空。默认使用回旋平台。可在 `LAYOUTS` 里按关卡名和战斗场编号设置独立布局，列号从左门起算，高度以路面为零，巡逻宽度用像素。海岸第 4 场（编号 5）使用连续台阶，测试从真实地图生成敌人，按轻击、借火、投器和追身或收线的顺序验证两种落点。泵站甲虫的突进持续 0.44 秒，都市盾卫的冲锋速度提高 25%。飞蛾与角色的垂直距离超过 224 px 时取消瞄准。

扩展时先在图鉴定义姿势、判定尺寸和攻击参数，再在 [AI](../src/systems/enemy.rs) 中接入行为。[状态](../src/components/enemy.rs) 统一管理巡逻、预警、攻击、收势、硬直和退场。地面巡逻按半身宽度限制在平台内。关底单位由 `BossPart` 排除在普通 AI 和接触伤害之外。

### 漫画场景与素材交接

远景以浮城的断续墨线和水粉云层统一画风，建筑细节集中在上半部。下半部留出低对比雾带，让深色角色、站立顶边和预警读得清。用[三联参考图](../assets/levels/mapBackground.png)核对海岸、峡谷和都市的色调。首关和终关共用前 126 列的桥面轮廓。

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

[LDtk 地图](../assets/levels/sky_city_of_winds.ldtk) 可用 LDtk 1.5.3 打开。地图为 1,152 × 48 格，每格 32 px，共 36,864 × 1,536 px。客户端读取单张、零偏移地图。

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
| Gameplay | 1 个起点、8 个检查点、90 个抓边点、67 个敌人出生点、7 对战斗门和 1 个终点。每对门与所属敌人共用 `arena` 编号。 |
| Collision | 1、2 为平台，3 为荆棘，4 为气流。每排外露且连续的顶边合并为一个单向碰撞面，拱桥或阳台精灵与碰撞面共用顶边。 |
| Decor、TerrainTiles | 仅供编辑器预览。运行时地形、灯、风向箭头和守卫素材位于 `assets/images/levels/`。 |

### 路线与战斗约束

- 31 段浮岛之间有 30 处缺口，主路最大间距和高差均为 96 px。支路设有 71 组高台和 23 处风井。长按跳跃可上 128 px 高台。离边起跳宽限 90 ms，落地前输入缓冲 150 ms。
- 每处缺口的救援底板低于较低一侧路面 160 px，中间踏板比底板高 96 px。主路与救援底板不可下穿。上层路线经过检查点横坐标也能激活灯，回头不会降低进度。
- 地面敌人的出生点必须对齐平台顶面。战斗场内仍有待生成的敌人或存活敌人时，门保持关闭。若清场后门仍未开，先检查出生点高度及 `arena` 编号。复活到场外会重新开门，关底战会重置主敌与辅助目标。
- 浮城用 `windheart.png` 等比铺满视口，随镜头缓慢移动。通用场景的视差背景初始化会跳过浮城。`follow_sky_vista` 从加载后的图片读取实际尺寸。音效和音乐由 [资源路径表](../src/asset_paths.rs) 指向 `assets/sounds/` 下的 OGG。

### 切关与本地存档

[关卡插件](../src/plugins/sky_level.rs) 在结算进入下一关时清除旧地图、玩家和攻击实体，重建玩家并保留角色选择与累计统计。暂停返回不会重建地图。复活保留本关已清战斗场，重置未结束的关底战。关卡加载完成且玩家就位后才开始物理模拟。

本地 v2 存档增加可选的 `game_state.campaign`，记录 `stage`、`checkpoint_id` 和按编号排序的 `completed_arenas`。检查点坐标在 LDtk 就绪后解析。暂停继续保留现场，读档从灯位重新开始。旧手动存档按浮城原坐标恢复，并匹配经过的最后一盏灯。旧版只含统计的自动存档不显示 `Continue`。

自动存档路径为[用户数据目录](../README.md#归潮--单人主线)下的 `save_data.json`，每 30 秒、激活新灯、清场和推进下一关时更新。[自动存档队列](../src/systems/save/autosave.rs)通过 Bevy 的 I/O 任务池串行写入，最多保留一份正在写入的快照和一份最新待写快照。成功后才更新磁盘存档记录。失败后按 2、4、8、16、30 秒的间隔重试，之后每 30 秒重试一次。暂停和返回菜单时队列继续工作，`Continue` 优先使用尚未写入的快照。正常退出时等待当前写入并尝试写完待存进度。强制终止进程会丢失尚未写入的进度。

手动存档保存在 `saves/`。同名覆盖前会保留一份 `.json.bak`。删除将文件与备份一同移入 `saves/.trash/`。恢复时若原名被占用，请先将现有存档改名。损坏存档从备份恢复时会保留原始 `.damaged` 文件。

主菜单按 `B` 从所选地图最右侧的灯位开始首领练习。练习禁用主线自动与手动存档，战胜首领后直接结算，重试复用复活流程并去掉复活保护。每次练习胜利只写入独立的 `practice.json`。需要从头试玩一整关且保留当前自动进度时，先手动存档或用隔离预览。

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
- **同步。** 客户端默认离线。用两个客户端分别点 `Online Preview`，验证 `Welcome`、全量及增量快照、远端移动与重连。服务端以 60 Hz 更新，尚未加载 LDtk 地形。关卡内客户端保留本地位置，仅插值远端角色。返回菜单时断开连接，清空旧队列与远端实体。客户端默认插值 100 ms、心跳间隔 5 秒、重连间隔 2 秒。输入状态、跳跃和攻击事件、会话恢复及快照字段见 [协议定义](../src/protocol.rs)。
- **位置。** Redis 约每 100 ms 批量写入 `player:{id}:pos`，值为 `x,y,vx,vy`。用 `redis-cli ping` 检查连接，`redis-cli GET player:9999:pos` 检查服务端 Bot。
- **存档。** 本地文件使用同目录原子替换。服务端的 [存档消费者](../src/database/worker.rs) 从 RabbitMQ 的 `q_save_game` 读取任务并写入 PostgreSQL。可在 [本地管理页](http://localhost:15672) 查看队列，结合 `docker compose logs rabbitmq postgres` 排查积压。队列为空时仍需核对数据库记录。

## 提交前检查

与 [Rust CI](../.github/workflows/rust-ci.yml) 保持一致。

```bash
python3 scripts/campaign.py --check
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
