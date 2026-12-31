// The browser's build, in a temporary copy of the tree.
import { execFileSync } from 'node:child_process'
import {
  cpSync,
  globSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs'
import { join, resolve } from 'node:path'

const app = resolve(import.meta.dirname, '../ui')
const root = resolve(app, '..')
// The tree as it is: ui/ beside look/ and the pictures of nix/.
const tree = mkdtempSync(join(app, '.controller-'))
const stage = join(tree, 'ui')
const src = join(stage, 'src')
const output = join(app, 'dist/controller')
const run = (cmd, ...args) =>
  execFileSync(join(app, 'node_modules/.bin', cmd), args, { cwd: stage, stdio: 'inherit' })

// The new look's icons and colours before a page has loaded (look/native.xcconfig; LOOK=NEW tries it).
const isNew =
  (process.env.LOOK ?? readFileSync(join(root, 'look/native.xcconfig'), 'utf8').match(/^LOOK = (.*)$/m)?.[1]) ===
  'NEW'
function wearNew() {
  const from = join(import.meta.dirname, 'new')
  const read = (file) => readFileSync(join(from, file), 'utf8')
  const edit = (file, part, by) => {
    const text = readFileSync(join(stage, file), 'utf8')
    if (!part.test(text)) throw new Error(`${file} has not the part that new/ replaces`)
    writeFileSync(join(stage, file), text.replace(part, () => by))
    return text
  }
  rmSync(join(stage, 'public'))
  cpSync(join(app, 'public'), join(stage, 'public'), { recursive: true })
  cpSync(join(from, 'public'), join(stage, 'public'), { recursive: true })
  const page = edit('index.html', /<link rel="icon"[^]*<\/style>/, read('head.html').trim())
  edit('public/sw.js', /<style>[^]*<\/style>/, `<style>\n${read('away.css')}</style>`)
  const name = page.match(/<title>(.*)<\/title>/)[1]
  const manifest = { name, short_name: name, ...JSON.parse(read('manifest.webmanifest')) }
  writeFileSync(join(stage, 'public/manifest.webmanifest'), JSON.stringify(manifest))
}

try {
  mkdirSync(stage)
  cpSync(join(root, 'look'), join(tree, 'look'), { recursive: true })
  for (const picture of globSync('nix/{modules,providers}/**/*.dots.txt', { cwd: root }))
    cpSync(join(root, picture), join(tree, picture))
  for (const file of ['package.json', 'tsconfig.json', 'tsr.config.json', 'src']) {
    cpSync(join(app, file), join(stage, file), {
      recursive: true,
      filter: (p) => !p.endsWith('.test.ts') && !p.endsWith('routeTree.gen.ts'),
    })
  }
  symlinkSync(join(app, 'public'), join(stage, 'public'), 'dir')
  for (const file of ['main.tsx', 'vite.config.ts', 'index.html']) {
    cpSync(join(import.meta.dirname, file), join(file === 'main.tsx' ? src : stage, file))
  }
  if (isNew) wearNew()
  cpSync(join(import.meta.dirname, 'client.test.mjs'), join(src, 'client.test.mjs'))
  execFileSync(process.execPath, ['--test', 'src/client.test.mjs'], {
    cwd: stage,
    stdio: 'inherit',
  })
  run('tsr', 'generate')
  run('tsc', '--noEmit')
  run('vite', 'build')
  mkdirSync(join(app, 'dist'), { recursive: true })
  rmSync(output, { recursive: true, force: true })
  renameSync(join(stage, 'dist'), output)
  console.log('Controller build done')
} finally {
  rmSync(tree, { recursive: true, force: true })
}
