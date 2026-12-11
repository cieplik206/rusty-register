/**
 * The libraries Bagisto's ported scripts reach as globals: each is installed on `window` by the
 * plugin named beside it, or loaded by the screen that uses it.
 */
export {}

declare global {
    /** `plugins/vee-validate.js`. */
    var defineRule: typeof import('vee-validate').defineRule
    /** `plugins/flatpickr.js`. */
    var Flatpickr: typeof import('flatpickr').default
    /** The theme code editor's CodeMirror, used only when a page loaded it. */
    var CodeMirror: any
}

