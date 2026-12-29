// Writes the recipe files in assets/recipes/produce from ProcThreeTree's catalogue of fruit
// and vegetables, and removes nothing. Every file is written afresh, so edit the
// descriptions here and not in the files.
//
//     node fruit/tools/produce.mjs <folder of a ProcThreeTree checkout>
//
// It reads the catalogue only: no generator runs. The credits are in
// fruit/NOTICE-TreeGen.md.
import { mkdirSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const [checkout] = process.argv.slice(2)
if (!checkout) throw Error('Give the folder of a ProcThreeTree checkout')
const { produceGroups, produceRows } = await import(
    pathToFileURL(resolve(checkout, 'src/nature/produce-catalog.js')))
const folder = new URL('../../assets/recipes/produce/', import.meta.url)

// Our names for the forms that ProcThreeTree calls something else.
const forms = {
    banana: 'banana_hand', finger: 'banana_finger', dragon: 'dragon_fruit', beanpod: 'bean_pod',
}

const descriptions = {
    'Apple Fruit': 'A red and gold apple with a woody stalk in its hollow.',
    'Pear Fruit': 'A green pear with russet at both ends and a curved stalk.',
    'Peach Fruit': 'A downy peach, blushed red on one side, with a seam from end to end.',
    'Orange Fruit': 'An orange with dimpled peel and the green button where it hung.',
    'Lemon Fruit': 'A yellow lemon with a blunt point at each end.',
    'Lime Fruit': 'A small green lime with fine-grained peel.',
    'Banana Hand': 'Five or six ripe bananas joined at the crown.',
    'Pineapple Fruit': 'A golden pineapple standing upright, with a crown of stiff leaves.',
    'Mango Fruit': 'A yellow and red mango on its side, with pale dots.',
    'Avocado Fruit': 'A dark avocado with pebbled skin.',
    'Coconut Fruit': 'A brown coconut wrapped in loose fibres, with three pores.',
    'Pomegranate Fruit': 'A leathery red pomegranate with a crown of dry sepals.',
    'Strawberry Fruit': 'A glossy strawberry on its side, with a ruff of green sepals.',
    'Watermelon Fruit': 'A long watermelon with dark, ragged stripes.',
    'Pumpkin Fruit': 'A deeply ribbed orange pumpkin with a crooked stalk.',
    'Butternut Squash': 'A pale squash with a long neck, on its side.',
    'Tomato Fruit': 'A glossy red tomato with a star of green sepals.',
    'Aubergine Fruit': 'A glossy dark purple aubergine with a green cap.',
    'Bell Pepper Fruit': 'A red bell pepper with four lobes and a thick green stalk.',
    'Cucumber Fruit': 'A dark green cucumber with pale lines and blunt warts.',
    'Courgette Fruit': 'A flecked green courgette with an angular stalk.',
    'Maize Cob': 'An ear of yellow maize with its husk stripped back.',
    'Potato Tuber': 'An uneven brown potato with eyes and a little soil.',
    'Carrot Root': 'A washed carrot with level grooves, fine roots and a stub of leaves.',
    'Beetroot Root': 'A dark red beetroot with cut leaf stalks and a thin root.',
    'Onion Bulb': 'A brown onion in dry scales, with a tuft of roots.',
    'Garlic Bulb': 'A white bulb of garlic with violet veins in its papery skin.',
    'Cabbage Head': 'A round green cabbage, its outer leaves open at the rim.',
    'Broccoli Head': 'A head of broccoli on a thick, branching stalk.',
    'Banana Finger': 'A single ripe banana.',
    'Kiwi Fruit': 'A brown, downy kiwi fruit.',
    'Dragon Fruit': 'A pink dragon fruit with green-tipped scales.',
    'Lychee Fruit': 'A small lychee in a bumpy red shell.',
    'Fig Fruit': 'A dark purple fig with green ribs at its neck.',
    'Green Grape Bunch': 'A bunch of green grapes on its side.',
    'Purple Grape Bunch': 'A bunch of dark purple grapes on its side, dulled by their bloom.',
    'Chilli Fruit': 'A thin, curved red chilli with a green stalk.',
    'Green Bean Pod': 'A long green bean, swollen where the seeds are.',
    'Leek Stem': 'A leek with a white shaft and its green leaves cut short.',
    'Champignon Mushroom': 'A white button mushroom, standing upright.',
}

const list = (name, values) => name + ':\n' + values.map((value) => '- ' + value + '\n').join('')
const colour = (hex) => '0x' + hex.slice(1)

mkdirSync(folder, { recursive: true })
for (const { seed, name, latin, type, form, height, leaf, tips, roughness, region, habitat, traits } of produceRows) {
    if (!descriptions[name]) throw Error(name + ' has no description')
    const group = Object.values(produceGroups).find(({ names }) => names.includes(name)).label
    const tags = [type.toLowerCase(), ...`${region} ${habitat} ${traits}`.split(' ')]
    const key = name.toLowerCase().replaceAll(' ', '_')
    writeFileSync(new URL(key + '.produce.yml', folder),
        `name: ${name}\ndescription: ${descriptions[name]}\ngroup: ${group}\n`
        + list('tags', [...new Set(tags)]) + list('aliases', [latin])
        + `produce:\n  default_seed: ${seed}\n  form: ${forms[form] ?? form}\n  height: ${height}\n`
        + `  color: ${colour(leaf)}\n  accent: ${colour(tips)}\n  roughness: ${roughness}\n`)
}
console.log('Wrote', produceRows.length, 'recipes')
