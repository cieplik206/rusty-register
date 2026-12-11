/**
 * Loads TinyMCE, the rich-text editor, from the panel's own build (`tinymce/` next to `assets/`)
 * the first time a screen needs it. The old panel loaded it from a CDN; the built panel serves
 * every file itself.
 */
type TinyMce = { init: (config: Record<string, unknown>) => Promise<unknown>; get: (id: unknown) => any }

declare global {
    var tinymce: TinyMce | undefined
}

let loading: Promise<TinyMce> | undefined

/** The URL of the build's `tinymce/` folder: this chunk lives in `assets/`. */
export function tinymceBase(): string {
    return import.meta.url.replace(/assets\/[^/]*$/, 'tinymce')
}

export function loadTinymce(): Promise<TinyMce> {
    if (window.tinymce) {
        return Promise.resolve(window.tinymce)
    }
    loading ??= new Promise((resolve, reject) => {
        const script = document.createElement('script')
        script.src = `${tinymceBase()}/tinymce.min.js`
        script.onload = () => (window.tinymce ? resolve(window.tinymce) : reject(new Error('TinyMCE did not load')))
        script.onerror = () => {
            loading = undefined
            reject(new Error(`TinyMCE could not be loaded from ${script.src}`))
        }
        document.head.appendChild(script)
    })
    return loading
}

/** Removes the editor on a textarea, so a screen Inertia navigates back to starts a fresh one. */
export function removeTinymce(selector: string): void {
    window.tinymce?.get(selector.replace('textarea#', ''))?.remove()
}
