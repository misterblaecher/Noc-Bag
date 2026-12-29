// Couleur vue de dessus des blocs vanilla. Les blocs de mods viennent de couleurs-mods.json.
const TEINTES = {
  white: 0xe9ecec, orange: 0xf07613, magenta: 0xbd44b3, light_blue: 0x3aafd9, yellow: 0xf8c527, lime: 0x70b919,
  pink: 0xed8dac, gray: 0x3e4447, light_gray: 0x8e8e86, cyan: 0x158991, purple: 0x792aac, blue: 0x35399d,
  brown: 0x724728, green: 0x546d1b, red: 0xa12722, black: 0x141519,
};
const BOIS = {
  dark_oak: 0x42290f, oak: 0xa2834f, spruce: 0x735532, birch: 0xc0af79, jungle: 0xa07351, acacia: 0xa85a32,
  mangrove: 0x763631, cherry: 0xe2b2ac, bamboo: 0xc1ad50, crimson: 0x653147, warped: 0x2b6963,
};
const EXACTES = {
  grass_block: 0x74a24a, dirt: 0x866043, coarse_dirt: 0x77553b, rooted_dirt: 0x90684d, podzol: 0x5c4019, mycelium: 0x6f6265,
  mud: 0x3c393c, farmland: 0x6f4a2c, dirt_path: 0x947a41, sand: 0xdbcfa3, red_sand: 0xbe6721, gravel: 0x84807f, clay: 0xa0a6b3,
  stone: 0x7e7e7e, granite: 0x956755, diorite: 0xbcbcbd, andesite: 0x888889, deepslate: 0x505053, tuff: 0x6c6d66, calcite: 0xdfe0dc,
  dripstone_block: 0x866b5c, bedrock: 0x555555, obsidian: 0x0f0a18, magma_block: 0x8e3f1f, lava: 0xd45a12, snow: 0xf4f8f8,
  snow_block: 0xf4f8f8, powder_snow: 0xf4f8f8, ice: 0x91b7fd, packed_ice: 0x8db4fa, blue_ice: 0x74a7fd, frosted_ice: 0x8cb5fc,
  moss_block: 0x596d2d, moss_carpet: 0x596d2d, netherrack: 0x612626, end_stone: 0xdbde9e, basalt: 0x505156, blackstone: 0x2a2329,
  soul_sand: 0x513e32, soul_soil: 0x4b392e, glowstone: 0xab8354, sculk: 0x0c1d24, oak_leaves: 0x4f7a2a, dark_oak_leaves: 0x406a22,
  spruce_leaves: 0x3d5f3d, birch_leaves: 0x6b8a45, jungle_leaves: 0x3f8a1f, acacia_leaves: 0x63892a, mangrove_leaves: 0x55802a,
  cherry_leaves: 0xe5adc2, azalea_leaves: 0x5a7330, flowering_azalea_leaves: 0x6f7a52, hay_block: 0xa68b0c, pumpkin: 0xc67618,
  melon: 0x6f911e, cactus: 0x55802b, sugar_cane: 0x94c065, wheat: 0xa6974a, lily_pad: 0x20802f, red_mushroom_block: 0xc82e2d,
  brown_mushroom_block: 0x957051, terracotta: 0x985e44, bricks: 0x976253, iron_block: 0xdcdcdc, gold_block: 0xf6d03e,
  copper_block: 0xc06c50, prismarine: 0x639c97, sea_lantern: 0xacc8be, sponge: 0xc3c04b, bookshelf: 0xa2834f, crafting_table: 0x78492a,
  chest: 0xa2834f, barrel: 0x86643b, furnace: 0x6e6e6e, seagrass: null, tall_seagrass: null, kelp: null, kelp_plant: null,
};
const MOTIFS = [
  [/water|bubble_column/, 'eau'],
  [/^(air|cave_air|void_air|light|barrier|structure_void)$/, null],
  [/(short_grass|tall_grass|fern|torch|flower|tulip|orchid|allium|poppy|dandelion|daisy|cornflower|lily_of|sapling|button|lever|tripwire|string|rail|redstone_wire|sign|banner|glass|chain|lantern|ladder|vine|roots|sprouts|bush|petals|lilac|peony|fire|cobweb|rod|iron_bars|snow_layer)$/, null],
  [/leaves$/, 0x4f7a2a], [/cobble|stone|furnace|observer|dispenser|dropper|piston/, 0x7a7a7a], [/deepslate/, 0x4a4a4d],
  [/sandstone/, 0xd8ca9b], [/quartz/, 0xebe5de], [/nether_brick/, 0x2c151a], [/copper/, 0xa9664c], [/ore$/, 0x7e7e7e], [/dirt|soil/, 0x866043],
];

export const EAU = 'eau';

export function faireCouleur(mods = {}) {
  const memoire = new Map();
  const vanilla = (n) => {
    if (n in EXACTES) return EXACTES[n];
    if (/water|bubble_column/.test(n)) return EAU;
    for (const [c, v] of Object.entries(TEINTES)) {
      if (n.startsWith(`${c}_`) && /wool|carpet|concrete|terracotta|bed$|shulker/.test(n)) return /terracotta/.test(n) ? melange(v, 0x8a5a44, 0.45) : v;
    }
    for (const [b, v] of Object.entries(BOIS)) if (n.includes(`${b}_`) && !/leaves|sapling|button|sign/.test(n)) return v;
    for (const [m, v] of MOTIFS) if (m.test(n)) return v;
    return 0x8a8178;
  };
  return (id) => {
    if (memoire.has(id)) return memoire.get(id);
    const [ns, n] = id.split(':');
    const v = ns === 'minecraft' ? vanilla(n) : id in mods ? (mods[id] === null ? null : parseInt(mods[id], 16)) : vanilla(n);
    memoire.set(id, v);
    return v;
  };
}

export function melange(a, b, t) {
  const c = (d) => Math.round(((a >> d) & 255) * (1 - t) + ((b >> d) & 255) * t) << d;
  return c(16) | c(8) | c(0);
}
