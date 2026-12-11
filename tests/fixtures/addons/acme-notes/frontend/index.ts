/**
 * Acme Notes' admin components, by the key the server names them with. Register them in the
 * shop's extensions entry (`resources/js/admin-extensions.ts`):
 *
 *     import { registerSectionComponents } from '@rusty-register/admin'
 *     import acmeNotes from './vendor/acme-notes'
 *
 *     registerSectionComponents(acmeNotes)
 */
import type { Component } from 'vue'

import OrderNotes from './OrderNotes.vue'

export { OrderNotes }

export default {
    'acme-notes.order-notes': OrderNotes,
} satisfies Record<string, Component>
