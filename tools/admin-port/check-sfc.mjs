// Compile every .vue file under the given directories and report parse/compile errors per file.
import { parse, compileScript, compileTemplate } from '@vue/compiler-sfc'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

function* walk(dir) {
    for (const name of readdirSync(dir)) {
        const p = join(dir, name)
        if (statSync(p).isDirectory()) yield* walk(p)
        else if (p.endsWith('.vue')) yield p
    }
}

let bad = 0
// With no directories: every screen the converter writes and the panel's own components.
const roots = process.argv.length > 2 ? process.argv.slice(2) : ['resources/js/pages', 'resources/js/admin']
for (const root of roots) {
    for (const file of walk(root)) {
        const src = readFileSync(file, 'utf8')
        const errors = []
        const { descriptor, errors: pe } = parse(src, { filename: file })
        errors.push(...pe)
        try {
            if (descriptor.script || descriptor.scriptSetup) {
                compileScript(descriptor, { id: 'x', inlineTemplate: !!descriptor.scriptSetup })
            } else if (descriptor.template) {
                const r = compileTemplate({ source: descriptor.template.content, filename: file, id: 'x' })
                errors.push(...r.errors)
            }
        } catch (e) {
            errors.push(e)
        }
        if (errors.length) {
            bad++
            console.log(`${file}`)
            for (const e of errors.slice(0, 3)) {
                const loc = e.loc?.start ? `${e.loc.start.line}:${e.loc.start.column}` : (e.loc ? `${e.loc.line}:${e.loc.column}` : "")
                console.log(`    ${loc} ${String(e.message ?? e).split('\n')[0].slice(0, 200)}`)
            }
        }
    }
}
console.log(`${bad} files with errors`)
