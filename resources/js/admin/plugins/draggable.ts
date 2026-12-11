import type { App } from 'vue'
import Draggable from 'vuedraggable'

/** `<draggable>`, which sortable lists use. */
export default {
    install(app: App): void {
        app.component('draggable', Draggable)
    },
}
