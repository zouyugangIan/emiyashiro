# 角色动画、招式与素材

[游戏设计与操作](../README.md) · [开发与关卡维护](development.md)

两人共享 7 组 30 行招式。完整键位见[战斗操作与连段](combat-controls.md)。[选招](../src/systems/combat/routes.rs)确定动作行，[战斗系统](../src/systems/combat.rs)记录起手方向、动作序号与前摇。固定步推进攻击剩余时间，渲染只读取时间线。攻击被解放或抓边打断时，旧序号的待发判定作废。

## 士郎的攻击帧

[参考行表](../assets/images/characters/reference/hf_shirou_attack_rows.json)收录 224 个参考格。地面、空中、重击各 5 行，每行 8 格。忍术 4 行、奥义 3 行，每行 8 格。机动和武器投影各 4 行，每行 6 格。表中的 70 毫秒用于预览，实际节拍见 [Action](../src/systems/combat/action.rs)。

- 地面第 5 行原图混入俯冲姿势和上行残影，实战用第 2 行上挑身体配合挑飞轨迹。滑步、冲刺、腾空踢和影斩避开残缺格、墙体和纯特效格。
- 前三种弓击使用修复弓姿，640 毫秒内第 400 毫秒离弦。武器投影末段第 5 格发射金箭。仅在判定时生成[箭矢](../src/systems/bow.rs)，长按轻击不触发投射。
- [轨迹](../src/systems/combat/trails.rs)按起手方向绘制，同一刀对每个目标最多造成一次伤害。只由首个有效命中触发顿帧和震屏。

## 士郎的图集

- **基础动作。** [hf_shirou.ron](../assets/animations/hf_shirou.ron) 编译时嵌入，修改后重新编译。待机、跑步、跳跃、蹲下、攻击、落地六组帧列表均不能为空，计时及速度参考值需为正且有限。`current_frame` 是序列位置，`frames[current_frame]` 才是图集索引。
- **播放。** [sprite_animation.rs](../src/systems/sprite_animation.rs) 根据垂直速度选择起跳、滞空和下落姿势。落地收势可被移动打断。调整攻击速度后，检查下一击开始前上一击是否已完成关键动作。
- **修复帧。** [shirou_repaired](../assets/images/characters/shirou_repaired) 下的 `locomotion.png` 有 16 帧，`bow.png` 有 8 帧拉弓和收弓姿势。`ground_attacks.png` 有 8 帧突刺和 8 帧低扫，替换轻击第 3、4 行。第 1、2、5 行来自 `reference/v2_generated/rows/`。冲刺第 5 帧和滑步第 3 帧用相邻完整姿势替代。
- **边界与原点。** 修复图不能按标准格等分。[authored_sprite.rs](../src/systems/authored_sprite.rs) 读取同名 JSON 中的矩形、身体原点和缩放值。换图时同步更新 JSON，左右转身后脚底要贴合碰撞体底边。新增图集还需更新 [asset_paths.rs](../src/asset_paths.rs) 和 [core.rs](../src/plugins/core.rs)。

## 樱的学院装图集

[八张透明图集](../assets/images/characters/sakura/)共 136 个独立姿势。基础动作包括四帧待机、八帧跑步、起跳、滞空、下落和蹲姿。其余七组覆盖[全部 30 行](../assets/images/characters/sakura_attack_rows.json)，每行四个独立姿势。旧的逐张 PNG 和重复整行的生成脚本已退役。

[播放器](../src/systems/image_sequence_animation.rs)按实际招式读取对应行。普通轻击用第二格接触，远程前三段用第三格释放，影斩用第二格。[法术](../src/systems/combat/spells.rs)独立于身体绘制。武器投影末段为近战枪刺。

每张 PNG 对应同名 JSON。`rect` 是左上角到右下角的像素范围，不含右、下边界。`origin` 标记横向身体中心及脚底基线。相邻动作在不同高度越过列边界时，`extension` 单独补画同一姿势的延伸部分，翻转时共用原点。换图时同步维护这些坐标、[路径](../src/asset_paths.rs)和接触帧。[生成提示词](sakura-art-prompts.md)随项目保存。

## 检查

```bash
python3 scripts/split_hf_shirou_attack_atlases.py --dry-run --fail-on-edge-contact
python3 scripts/audit_hf_shirou_attack_atlases.py --out tmp/hf_shirou_attack_audit --fail-on-issues
python3 scripts/audit_shirou_repaired.py
cargo test --lib reference_attack_assets_tests
```

透明孔洞警告可能来自特效，也可能来自角色缺损。对照实际使用的帧，检查左右转身时的脚底、投射物离手位置、追击衔接和打断后是否残留判定。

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
