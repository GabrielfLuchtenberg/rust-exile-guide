import { readFileSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [checkout, output = path.join(import.meta.dirname, 'item-language.json')] = process.argv.slice(2);
if (!checkout) {
  throw new Error('Usage: node generate-item-language.mjs <pinned-upstream-checkout> [output.json]');
}
const upstream = path.resolve(checkout);
const upstreamCommit = '6fdfde3891f66b288f6acda5828e912335ced12c';

registerHooks({
  resolve(specifier, context, next) {
    const relativeTsImport = specifier.startsWith('./') && !path.extname(specifier)
      && context.parentURL?.endsWith('.ts');
    return next(relativeTsImport ? specifier + '.ts' : specifier, context);
  },
});

const fromUpstream = (file) => pathToFileURL(path.join(upstream, file)).href;
const lang = await import(fromUpstream('renderer/src/parser/item-lang.ts'));
const game = await import(fromUpstream('renderer/src/parser/item-lang-game.ts'));
const parser = await import(fromUpstream('renderer/src/parser/item-parser.ts'));
const readJson = (file) => JSON.parse(readFileSync(file, 'utf8'));

const pairs = [
  ['explicit.life', '+# to maximum Life', '+# de vida máxima'],
  ['explicit.fire', '+#% to Fire Resistance', '+#% à resistência a dano de fogo'],
  ['explicit.cold', '+#% to Cold Resistance', '+#% à resistência a dano de frio'],
  ['explicit.lightning', '+#% to Lightning Resistance', '+#% à resistência a dano elétrico'],
  ['explicit.movement', '#% increased Movement Speed', 'Velocidade de movimento aumentada em #%'],
  ['explicit.armour_evasion', '#% increased Armour and Evasion', 'Armadura e evasão aumentadas em #%'],
  ['explicit.ward', '#% increased Runic Ward', 'Salvaguarda Rúnica aumentada em #%'],
  ['explicit.rarity', '#% increased Rarity of Items found', 'Raridade de itens encontrados aumentada em #%'],
  ['explicit.spirit', '+# to Spirit', '+# de espírito'],
  ['explicit.dex', '+# to Dexterity', '+# à Destreza'],
  ['explicit.str', '+# to Strength', '+# à Força'],
  ['explicit.charm', 'Has # Charm Slot', 'Tem # espaço de patuá'],
  ['explicit.physical', '#% increased Physical Damage', 'Dano físico aumentado em #%'],
  ['explicit.fire_damage', 'Adds # to # Fire Damage', 'Adiciona de # a # de dano de fogo'],
  ['explicit.lightning_damage', 'Adds # to # Lightning Damage', 'Adiciona de # a # de dano elétrico'],
  ['explicit.crit', '+#% to Critical Hit Chance', '+#% à chance de golpe crítico'],
  ['explicit.negative', '#% less Damage', '-#% de dano'],
  ['explicit.multiline', '+# to maximum Mana\n#% increased Energy Shield', '+# de mana máximo\nEscudo de energia aumentado em #%'],
  ['explicit.slot', '+# allowed Suffix Modifier', '+# modificador de sufixo permitido'],
  ['pseudo.pseudo_total_elemental_resistance', '+#% total Elemental Resistance', '+#% total de Resistências Elementais'],
  ['pseudo.pseudo_total_life', '+# total maximum Life', '+# total de Vida máxima'],
  ['pseudo.pseudo_increased_movement_speed', '#% increased Movement Speed', '#% de aumento da Velocidade de Movimento'],
  ['pseudo.pseudo_number_of_empty_suffix_mods', '# Empty Suffix Modifiers', '# Modificadores de Sufixo Vazios'],
  ['pseudo.pseudo_number_of_uses_remaining', '# uses remaining (Tablets)', '# usos restantes (tábuas)']
];

function fixtureData(language) {
  const english = language === 'en';
  return {
    stats: [{ entries: pairs.map(([id, en, pt]) => ({ id, text: english ? en : pt })) }],
    items: [{
      id: 'Equipment',
      entries: english
        ? [{ type: 'Gold Ring' }, { type: 'Heavy Belt' }]
        : [{ type: 'Anel de Ouro' }, { type: 'Anel Rúnico' }, { type: 'Cinto Pesado' }],
    }],
    static: [
      { id: 'Currency', entries: [{ text: english ? 'Chaos Orb' : 'Orbe do Caos' }] },
      { id: 'unique', entries: [{ name: english ? "Alpha's Howl" : 'Uivo do Alfa' }] },
    ],
  };
}

const cache = process.env.TRADE_DATA_DIR;
const mode = cache ? 'real-trade-data' : 'deterministic';
const en = cache ? readJson(path.join(cache, 'trade-data-en.json')) : fixtureData('en');
const pt = cache ? readJson(path.join(cache, 'trade-data-pt.json')) : fixtureData('pt');

const names = readJson(path.join(upstream, 'renderer/public/data/names-pt.json'));
const dictionaries = {
  ...lang.buildDicts(
    names,
    lang.buildStatMap(pt.stats, en.stats),
    lang.buildNameMap(en.items, pt.items, en.static, pt.static),
  ),
  byId: lang.buildStatTexts(pt.stats, en.stats),
};
const gameDictionaries = game.buildGameDicts(dictionaries);
const originals = readFileSync(path.join(upstream, 'scripts/fixtures/itens-pt.txt'), 'utf8')
  .replace(/\r/g, '').split(/\n=====\n/);

const additional = [
  '', 'not an item', 'Item Class: Rings',
  'Item Class: Rings\nRarity: Rare\nDoom Circle\nGold Ring\n--------\nItem Level: 83\n--------\n+55(40-60) to maximum Life\n--------\nCorrupted',
  'Item Class: Boots\nRarity: Magic\nFleet Iron Greaves of Fire\n--------\nArmour: 42\n--------\nRequirements:\nLevel: 12\nStr: 20\n--------\n{ Prefix Modifier "Fleet" (Tier: 2) — Speed }\n20(15-20)% increased Movement Speed\n{ Suffix Modifier "of Fire" (Tier: 1) }\n+30(25-35)% to Fire Resistance',
  'Item Class: Gems\nRarity: Gem\nArc\n--------\nLevel: 20\nQuality: +20%\n--------\nCorrupted',
  'Classe do Item: Botas\r\nRaridade: Mágico\r\nSabatões de Aço Escuro Runiforjados da Rapidez\r\n--------\r\nRequisitos:\r\nNível: 80 (não atendido)\r\nForça: 59\r\n--------\r\n{ Modificador de Prefixo "Teste" (Nível: 2) — 20% Increased }\r\nVelocidade de movimento aumentada em 20(10–30)%\r\n-7% de dano\r\nTexto desconhecido (runa)',
  'Classe do Item: Cintos\nRaridade: Único\nCaça-cabeças\nCinto Pesado\n--------\n{ Modificador Implícito }\nTem 2 espaços de patuá\n--------\nSem Identificação\nEspelhado\nSantificado',
  'Classe do Item: Botas\nRaridade: Normal\nBotas\n--------\n{ Modificador }\nEscudo de energia reduzido em 12%\n+15 de mana máximo\n--------\nResta 1 utilização',
  'Item Class: Jewels\nRarity: Normal\nTime-Lost Ruby\n--------\nUnidentified',
  'Item Class: Tablets\nRarity: Normal\nOverseer Tablet\n--------\n8 uses remaining',
  'Classe do Item: Botas\nRaridade: Raro\nItem\nBase\n--------\n{ não fechado\nmodificador desconhecido\n--------',
  'Item Class: Rings\nRarity: Rare\nTest\n--------\nItem Level: 9007199254740993\n--------\n{ Prefix Modifier (Tier: 2) }\n-1.5(-2–-1) test',
  'Item Class: Belts\nRarity: Rare\nTest\n--------\nItem Level: unknown\n--------\n{ Unknown }\nText',
  'Classe do Item: Botas\nRaridade: Raro\nUivo do Alfa\n--------\n{ Modificador }\n+55 de vida máxima (implícito)'
];

const inputs = [
  ...originals.map((raw, index) => ({ raw, label: 'upstream-pt-' + index })),
  ...originals.map((raw, index) => ({
    raw: lang.translateItemText(raw, dictionaries),
    label: 'upstream-en-' + index,
  })),
  ...additional.map((raw, index) => ({ raw, label: 'edge-' + index })),
];
const items = inputs.map(({ raw, label }) => {
  const translated = lang.translateItemText(raw, dictionaries);
  const parsed = parser.parseItem(translated);
  return {
    label,
    raw,
    isPortuguese: lang.isPtItemText(raw),
    translated,
    untranslated: lang.untranslatedMods(raw, translated),
    parsed: parsed ?? null,
    modifiersPage: parsed ? parser.modifiersPage(parsed) : null,
  };
});

const statInputs = [
  ...pairs.map(([id, en]) => ({ text: en.replace(/#/g, '8'), id })),
  { text: '+38% total Elemental Resistance', id: 'pseudo.pseudo_total_elemental_resistance' },
  { text: '+55 total maximum Life', id: 'pseudo.pseudo_total_life' },
  { text: '35% increased Movement Speed', id: 'pseudo.pseudo_increased_movement_speed' },
  { text: '35% increased Movement Speed' },
  { text: '2 Empty Suffix Modifiers', id: 'pseudo.pseudo_number_of_empty_suffix_mods' },
  { text: '12% reduced Movement Speed' },
  { text: 'Has 2 Charm Slot' },
  { text: '  +55 to maximum Life  ' },
  { text: 'unrecognized stat' },
  { text: '+20% to Fire Resistance', id: 'missing' },
  { text: '+3 to maximum Mana', id: 'explicit.multiline' },
  { text: '10% increased Energy Shield', id: 'explicit.multiline' },
];

const copiedModifiers = new Set();
for (const item of items.slice(0, originals.length)) {
  for (const modifier of item.parsed?.mods ?? []) {
    for (const parts of modifier.lines) {
      copiedModifiers.add(parts.map((part) => part.text ?? part.shown ?? '').join(''));
    }
  }
}
statInputs.push(...[...copiedModifiers].map((text) => ({ text })));
const stats = statInputs.map(({ text, id }) => ({
  text,
  id,
  expected: game.gameStat(text, id, gameDictionaries),
}));
const props = [
  'Armour: 147',
  'Runic Ward: 292',
  'Item Rarity: 15%',
  'Total DPS: 512.3',
  'Requires: 20 Str',
  'Unknown: 3',
  'Armour:',
  'armour: 1',
].map((text) => ({ text, expected: game.gameProp(text, gameDictionaries) }));
const gameNames = ['Chaos Orb', "Alpha's Howl", 'Gold Ring', 'Heavy Belt', 'Unknown']
  .map((text) => ({ text, expected: gameDictionaries.names.get(text) ?? null }));

const corpus = { upstreamCommit, mode, names, en, pt, items, stats, props, gameNames };
writeFileSync(output, JSON.stringify(corpus, null, 2) + '\n');
console.log(JSON.stringify({ mode, items: items.length, stats: stats.length, props: props.length, gameNames: gameNames.length }));
