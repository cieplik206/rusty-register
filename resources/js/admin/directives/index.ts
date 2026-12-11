import type { App } from 'vue'

import Code from './code.js'
import Debounce from './debounce.js'
import FocusTrap from './focus-trap'
import Slugify from './slugify.js'
import SlugifyTarget from './slugify-target.js'

/** The directives the screens use: `v-slugify`, `v-slugify-target`, `v-debounce`, `v-code`, and
 * `v-focus-trap` for dialog and drawer panels. */
export function installDirectives(app: App): void {
    app.directive('slugify', Slugify)
    app.directive('slugify-target', SlugifyTarget)
    app.directive('debounce', Debounce)
    app.directive('code', Code)
    app.directive('focus-trap', FocusTrap)
}
