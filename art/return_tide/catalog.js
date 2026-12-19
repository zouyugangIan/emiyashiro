// Authoring data shared by the offline viewer and the exported JSON.
const tide = {
  weapons: [
    {id:'dart', name:'燕钉', rect:[24,21,601,620], steps:6, flight:16, delta:[320,0], damage:[3,7],
      line:'平射定点', tip:'先钉住远处目标，再起跳收线。去程和回程可以各走一条路。'},
    {id:'wheel', name:'潮轮', rect:[660,22,1221,593], steps:9, flight:16, delta:[288,0], damage:[2,5],
      line:'贯穿双敌', tip:'投向排成一线的两只敌人。穿过第一只，停在第二只，回来时再切一遍。'},
    {id:'bell', name:'风铃', rect:[63,635,570,1234], steps:8, flight:16, delta:[192,192], damage:[2,4],
      line:'斜上接力', tip:'斜向上投，追到飞蛾旁边再弹起。俯瞰战场，给下一击挑个落点。'},
    {id:'anchor', name:'坠锚', rect:[645,623,1229,1245], steps:11, flight:16, delta:[96,-256], damage:[5,8],
      line:'越层下投', tip:'从高处向下抛锚。落点确定后，选择俯冲追击，或留在上层把锚拉回来。'}
  ],
  relics: [
    {id:'lens', name:'灯塔透镜', rect:[105,1,405,503], stage:'dusk_coast', place:'黄昏海岸', col:106,
      perk:'潮眼多留 36 步，收线收势多 4 步。', trial:'让回线切中两只敌人，或一敌一扣。'},
    {id:'turbine', name:'铜叶涡轮', rect:[552,46,970,476], stage:'tidal_station', place:'潮汐泵站', col:77,
      perk:'下穿后半秒内收线，可多消一枚普通弹。', trial:'无伤完成下穿、消弹、返回上层。'},
    {id:'eclipse', name:'日蚀扣', rect:[1047,4,1512,503], stage:'red_canyon', place:'赤岩峡谷', col:95,
      perk:'蹬墙后 24 步内，首刀转向前方近敌。', trial:'落地前完成蹬壁、斩杀、借火。'},
    {id:'feather', name:'风信羽', rect:[61,516,485,1024], stage:'sky_city_of_winds', place:'风之浮城', col:189,
      perk:'借火后按住跳可滑翔 24 步，期间无法投器。', trial:'落地前借风、追身、借火各一次。'},
    {id:'ticket', name:'末班车票', rect:[495,591,1033,940], stage:'moon_city', place:'月夜都市', col:201,
      perk:'追身时按反向急停，放弃末端一斩。', trial:'急停躲开预警，重击原施招者。'},
    {id:'glass', name:'倒流沙漏', rect:[1140,505,1422,1012], stage:'inverted_harbor', place:'倒悬港湾', col:60,
      perk:'回响从第 42 步提前到第 24 步。', trial:'离开原位后，让回响打中目标。'}
  ],
  field: ['dart','wheel','bell','anchor','cap','rail','foot','socket','ember','lantern','plinth','line'],
  effects: ['eye','recall','chase','spring','kick','collect']
}
if (typeof module !== 'undefined') module.exports = tide
