/**
 * The shop's admin extensions: the Vue components add-on packages render in the panel's
 * sections, registered under the keys the packages document.
 *
 * `rusty-register:publish` created this file once and never overwrites it: it is the shop's.
 * An add-on's sources are published to `resources/js/vendor/<package>/`; import them here and
 * register them, then build: `npm run build:admin-extensions`. The build lands in
 * `public/themes/admin/extensions`, which the panel loads before its own bundle. Nothing here
 * copies or changes a core screen.
 *
 *     import { registerSectionComponents } from '@rusty-register/admin'
 *     import acmeNotes from './vendor/acme-notes'
 *
 *     registerSectionComponents(acmeNotes)
 */
import '../css/admin-extensions.css'
