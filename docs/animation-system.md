# 角色动画、招式与素材

[游戏设计与操作](../README.md) · [开发与关卡维护](development.md)

先按角色选素材。士郎使用图集，部分帧由独立矩形替换。樱使用逐张 PNG。两人共享攻击状态，切帧方式各自独立。

## 动作从输入到画面

1. [combat.rs](../src/systems/combat.rs) 根据按键、空中或蹲下状态确定招式，处理连段、前摇、位移、命中框与特效。逐招名称和用途见 [攻击行表](../assets/images/characters/reference/hf_shirou_attack_rows.json)。
2. [presentation.rs](../src/plugins/presentation.rs) 先同步朝向，再更新攻击计时。士郎随后选择动作、推进图集帧。樱在攻击计时更新后按独立序列切图。
3. 检查动作衔接时，先确认输入选中的 `AttackAnimationStyle`，再核对播放器最终选用的素材。输入行、特效行和角色身体帧可能不同。

### 士郎的招式表

下表为普通状态。规格按列 × 行表示，行号从 1 开始。每个标准参考格为 256 × 256 px。

共 7 组、30 行、224 个参考格。表中效果按行号排列。直接选招时，`Y/U/I/O/P` 依次对应第 1 至 5 行。

| 动作 | 规格 | 循环与选招 | 逐行效果 |
| --- | --- | --- | --- |
| 地面轻击 | 8 × 5 | 地面 `J/Z/L`，可直接选行 | 快刺、上挑、长突刺、低位环扫、月牙挑飞 |
| 重击 | 8 × 5 | `K`，按住 `Shift` 选行 | 下劈、纵斩、长枪突进、低旋斩、爆发 |
| 空中连击 | 8 × 5 | 空中 `J/Z/L`，可直接选行 | 滞空斩、前刺、俯冲、回旋、重坠 |
| 机动 | 6 × 4 | 蹲下轻击轮换 1、2 行，蹲下选行时 `P` 同 `O` | 冲刺、滑步、后撤残影、腾空踢 |
| 忍术与弓 | 8 × 4 | `X` 轮换 1–3 行，`Shift+X` 选第 4 行 | 火矢、风刃、雷柱、影斩 |
| 奥义 | 8 × 3 | 蹲下 `K` | 剑雨、交叉斩、金色投影场 |
| 武器投影 | 6 × 4 | 蹲下 `X` | 短剑、双刃、长剑、弓形速射 |

### 1P 动作复核与实装

- **出招节拍。** [Action](../src/systems/combat/action.rs) 用攻击序号、起手方向和前摇定位接触帧。输入缓存可在收招时接续，长奥义结束前仍保留连段。地面、跳跃和蹲姿各自恢复到基础图集。行表中的 70 ms 供素材预览使用。
- **身体与特效。** 突刺、低扫使用修复帧。滑步和冲刺避开断肢格，腾空踢只取离墙姿势。遇到纯特效格，身体保持有效姿势，爆发图另在命中位置播放。[轨迹](../src/systems/combat/trails.rs) 根据判定范围和起手朝向绘制，打中多人时每个目标扣血一次，震屏和顿帧只触发一次。
- **投射。** 站立或空中按住 `J` 达 0.30 秒会追加一次投射请求。前三段共用修复弓姿，在第 6 帧（0.40 秒）放箭。影斩使用第 4 行身体和残影。武器投影末段在第 5 帧射出金箭。[五种投射物](../src/systems/bow.rs) 各有速度和碰撞范围，碰到护盾即消散。
- **反馈。** 挥空、普通命中、重击和格挡分别播放声音。受击可中断普通怪物的蓄力，打在首领护盾上只显示蓝色火花。保护解除后，命中反馈随招式强度变化。

Overedge 的开启条件与计时见 [shirou.rs](../src/systems/shirou.rs)，特殊选行顺序见 `combat.rs` 中的 `OVEREDGE_*_ROWS`。调整时分别验证普通状态、开启瞬间和效果结束后的第一击。

## 士郎的图集

- **基础动作。** [hf_shirou.ron](../assets/animations/hf_shirou.ron) 编译时嵌入，修改后重新编译。待机、跑步、跳跃、蹲下、攻击、落地六组帧列表均不能为空，计时及速度参考值需为正且有限。`current_frame` 是序列位置，`frames[current_frame]` 才是图集索引。
- **播放。** [sprite_animation.rs](../src/systems/sprite_animation.rs) 根据垂直速度选择起跳、滞空和下落姿势。落地收势可被移动打断。调整攻击速度后，检查下一击开始前上一击是否已完成关键动作。
- **修复帧。** [shirou_repaired](../assets/images/characters/shirou_repaired) 下的 `locomotion.png` 有 16 帧，`bow.png` 有 8 帧拉弓和收弓姿势。`ground_attacks.png` 有 8 帧突刺和 8 帧低扫，替换轻击第 3、4 行。第 1、2、5 行来自 `reference/v2_generated/rows/`。冲刺第 5 帧和滑步第 3 帧用相邻完整姿势替代。
- **边界与原点。** 修复图不能按标准格等分。[authored_sprite.rs](../src/systems/authored_sprite.rs) 读取同名 JSON 中的矩形、身体原点和缩放值。换图时同步更新 JSON，左右转身后脚底要贴合碰撞体底边。新增图集还需更新 [asset_paths.rs](../src/asset_paths.rs) 和 [core.rs](../src/plugins/core.rs)。

## 樱的图片序列

[构建脚本](../scripts/build_sakura_jk_attack_frames.py) 从 `assets/images/characters/sakura_jk/` 读取 `base_movement_v3.png` 和 `modules/` 下的七组源图。源图统一朝右，按行从左向右排列，单元边缘留透明间距。

8 张基础动作输出到 `sakura_jk/base_frames/`，224 张攻击帧和 [清单](../assets/images/characters/sakura_attack/frames/manifest.json) 输出到 `sakura_attack/frames/`。每张 256 × 256 px。[播放器](../src/systems/image_sequence_animation.rs) 切换独立图片，进入状态立即显示首帧，卡顿时补进度。不要给樱挂 `TextureAtlas`。

## 重建与检查

在仓库根目录使用安装了 Pillow 的 Python 3。士郎的参考图检查和修复图检查覆盖不同文件，换图后都要运行。

```bash
python3 scripts/split_hf_shirou_attack_atlases.py --dry-run --fail-on-edge-contact
python3 scripts/audit_hf_shirou_attack_atlases.py --out tmp/hf_shirou_attack_audit --fail-on-issues
python3 scripts/audit_shirou_repaired.py
cargo test --lib reference_attack_assets_tests
```

需要拆出参考帧时执行 `python3 scripts/split_hf_shirou_attack_atlases.py --out tmp/hf_shirou_attack_frames`。检查 `tmp/hf_shirou_attack_audit/report.json` 与 `tmp/shirou_repaired_review/` 的预览。透明孔洞可能来自特效，也可能来自角色缺损，应对照实际播放帧判断。

仅在樱的源图变更后运行以下第一行，它会覆盖输出帧和清单。只验证现有文件时执行第二行。

```bash
python3 scripts/build_sakura_jk_attack_frames.py
cargo test --lib sakura_attack_plan_has_all_standalone_runtime_images
```

试玩时检查转身是否横移、短跳落地是否滑帧、连段能否衔接、分身是否多出角色本体，以及两人切换动作时脚底是否漂移。

<details>
<summary>士郎修复图的原始生成记录（尺寸以 PNG 和同名 JSON 为准）</summary>

Tool: built-in `image_gen` (two calls). Source PNGs copied unchanged into assets/images/characters/shirou_repaired/.

## Locomotion

Use case: identity-preserve.
Asset type: production transparent PNG 2D side-scrolling game locomotion sprite atlas.
Input image 1 (core sheet) and image 2 (run sheet) are EDIT TARGETS with damaged transparency and stiff incomplete motions. Input image 3 (ground light attack row) is the AUTHORITATIVE character identity, clothing, proportions and painted anime sprite style reference.
Primary request: replace the damaged core/run movements with ONE cohesive movement sprite sheet of HF Shirou matching image 3: short red hair, brown open jacket, white shirt, navy jeans, brown shoes, red-black glowing left forearm. Face and move towards the RIGHT. Draw complete opaque body interiors, intact shirt, jeans, both shoes and hands; no holes, fragmented limbs, cut-off weapons or body parts.
Composition: exactly 1024x1024 pixels, invisible regular 4 columns x 4 rows of 256x256 pixels each. EXACTLY 16 separate full-body figures, one in each cell, never straddling a cell. Horizontal hip anchor at cell x=128, head approximately y=52 for standing figures, standing sole baseline y=236. Keep all body/effects inside x=22..234 and y=20..240 of each cell, with transparent gutters. Identical character scale in every cell, no automatic zoom to fill space.
Row 1 (cells 0,1,2,3): four subtle relaxed ready idle breathing poses, facing right three-quarter, grounded feet on same baseline.
Row 2 (cells 4,5,6,7): first half of a RUN cycle, four DISTINCT sequential poses: right foot contact, right leg compression, left leg passing, airborne extension.
Row 3 (cells 8,9,10,11): second half of SAME RUN cycle: left foot contact, left leg compression, right leg passing, airborne extension returning smoothly to row 2 cell 1. Eight complete and anatomically coherent poses. Preserve constant body size and moderate forward lean.
Row 4 (cells 12,13,14,15): jump takeoff with extending legs, airborne apex with knees tucked, descending with feet prepared below body, compact grounded crouch/landing with both feet intact. Keep hip x anchor consistent.
Style: crisp high-quality hand-painted anime game sprites, clean silhouette, restrained shading, consistent lighting matching reference 3, readable at 160px display size.
Background: genuine alpha transparency, NOT a visible checkerboard, no black or white filled backdrop.
Constraints: no text, no labels, no numbers, no grid lines, no shadows beyond feet, no extra character, no detached body fragments, no VFX covering torso, no transparency inside solid clothing. One 4x4 sheet only.

## Ground thrust and low sweep

Use case: precise-object-edit.
Asset type: production transparent 2D side-scroller sprite sheet replacing TWO damaged HF Shirou attacks.
Input image 1 is the edit target/source for the character style and the damaged thrust/low sweep moves in its rows 3 and 4. Input image 2 is the clean identity reference.
Create ONE square atlas with EXACTLY 16 separate complete character poses, in a uniform 4 columns by 4 rows arrangement, one figure in every cell with very wide clear transparent gutters. Keep each figure fully inside its own cell, centered at the same horizontal hip origin and grounded sole baseline in every frame. All frames face and attack RIGHT. Character scale is identical in all 16 cells.
Rows 1 and 2 together are an 8-frame grounded FORWARD THRUST: guarded anticipation, draw glowing red-black forearm back, thrust forward, full extension with a short intact red blade, impact held with small red spark, deceleration, retract, return to guard. Keep both feet and body intact and grounded; no detached boot, no separate floating blade tip.
Rows 3 and 4 together are an 8-frame LOW HORIZONTAL SWEEP: crouch guard, coil, sweep forward near knee height, full sweeping red arc, follow through, settle weight, lift to ready, return to guard. Clean body fully visible through all frames; red arc stays compact and away from cell boundaries.
Identity: red-haired anime young man, brown jacket, white shirt, navy jeans, brown shoes, red-black glowing arm, same as clean reference.
Style: detailed sharp painted anime game sprite matching provided reference. Black outlines and subtle cel shading. A complete consistent person in each cell. Complete opaque clothing and skin, NO accidental transparent holes.
Output actual transparent PNG background, square 4x4 sheet, no checker pattern, no labels, no text, no lines, no scenery, no detached effects or extra characters. Leave at least 12% of each cell dimension clear all round; the whole character and any slash must fit in the central 76% of each cell. Character standing height around 58% of cell height, consistent throughout, sole line around 87% of cell height. Absolutely no limbs, hair, blade tips or effects crossing any cell boundary.

</details>
