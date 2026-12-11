/**
 * `v-focus-trap="close"`: the panel of a dialog or drawer, mounted when it opens and unmounted
 * when it closes.
 *
 * - On mount it remembers the element that had the focus (the opener) and moves the focus inside.
 * - While it is the topmost open panel, Tab and Shift+Tab cycle inside it, and Escape calls `close`.
 * - On unmount it hands the focus back to the opener, when the opener is still on the page.
 */
import type { Directive } from 'vue'

type Trap = {
    el: HTMLElement
    opener: HTMLElement | null
    close: (() => void) | undefined
}

const stack: Trap[] = []
const traps = new WeakMap<HTMLElement, Trap>()

const FOCUSABLE = [
    'a[href]',
    'button:not([disabled])',
    'input:not([disabled]):not([type="hidden"])',
    'select:not([disabled])',
    'textarea:not([disabled])',
    '[tabindex]:not([tabindex="-1"])',
    '[contenteditable="true"]',
].join(',')

function focusable(el: HTMLElement): HTMLElement[] {
    return Array.from(el.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
        (node) => !node.closest('[hidden]') && node.getClientRects().length > 0,
    )
}

function onKeydown(event: KeyboardEvent): void {
    const top = stack[stack.length - 1]
    if (!top) {
        return
    }
    if (event.key === 'Escape') {
        event.stopPropagation()
        event.preventDefault()
        top.close?.()
        return
    }
    if (event.key !== 'Tab') {
        return
    }
    const nodes = focusable(top.el)
    if (!nodes.length) {
        event.preventDefault()
        top.el.focus()
        return
    }
    const first = nodes[0]!
    const last = nodes[nodes.length - 1]!
    const active = document.activeElement as HTMLElement | null
    if (event.shiftKey && (active === first || !top.el.contains(active))) {
        event.preventDefault()
        last.focus()
    } else if (!event.shiftKey && (active === last || !top.el.contains(active))) {
        event.preventDefault()
        first.focus()
    }
}

export const FocusTrap: Directive<HTMLElement, (() => void) | undefined> = {
    mounted(el, binding) {
        const trap: Trap = {
            el,
            opener: document.activeElement instanceof HTMLElement ? document.activeElement : null,
            close: binding.value,
        }
        traps.set(el, trap)
        if (!stack.length) {
            document.addEventListener('keydown', onKeydown, true)
        }
        stack.push(trap)
        if (!el.hasAttribute('tabindex')) {
            el.setAttribute('tabindex', '-1')
        }
        if (!el.contains(document.activeElement)) {
            const target =
                el.querySelector<HTMLElement>('[autofocus]') ??
                focusable(el).find((node) => !node.matches('[data-dismiss]')) ??
                el
            target.focus({ preventScroll: true })
        }
    },
    updated(el, binding) {
        const trap = traps.get(el)
        if (trap) {
            trap.close = binding.value
        }
    },
    unmounted(el) {
        const trap = traps.get(el)
        const index = trap ? stack.indexOf(trap) : -1
        if (index >= 0) {
            stack.splice(index, 1)
        }
        if (!stack.length) {
            document.removeEventListener('keydown', onKeydown, true)
        }
        const opener = trap?.opener
        const active = document.activeElement
        if (opener?.isConnected && (!active || active === document.body || el.contains(active))) {
            opener.focus({ preventScroll: true })
        }
    },
}

export default FocusTrap
