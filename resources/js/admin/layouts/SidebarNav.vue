<!--
    The admin menu, built by the server from the menu tree and the admin's permissions
    (`panel.menu`), in its order and groups. Two variants share it:

    - `sidebar`: the fixed desktop sidebar. Inactive groups open as a flyout on hover or when the
      keyboard focus enters them; when the sidebar is collapsed every group is a flyout.
    - `drawer`: the mobile menu, inside the drawer the header's menu button opens.

    The deepest link leading to the current page carries `aria-current="page"`; the groups above it
    carry `aria-current="true"`.
-->
<script setup lang="ts">
import { Link } from '@inertiajs/vue3'
import { computed } from 'vue'

import { $route, $routeIs, panel, type MenuItem } from '@admin/runtime'

const props = defineProps<{ variant: 'sidebar' | 'drawer' }>()

const items = computed(() => panel().menu)
const helpUrl = computed(() => $route('admin.help.index'))
const isHelpActive = computed(() => $routeIs('admin.help.index'))

/** `page` on the active link with no active child, `true` on an active link above it. */
function current(item: MenuItem): 'page' | 'true' | undefined {
    if (!item.active) {
        return undefined
    }
    return item.children.some((child) => child.active) ? 'true' : 'page'
}

const HEADER_HEIGHT = 56

/** Keep a flyout inside the window: lift it when it would run past the bottom edge. */
function adjustSubMenuPosition(event: Event): void {
    if (props.variant !== 'sidebar') {
        return
    }
    const menuContainer = event.currentTarget as HTMLElement
    const subMenuContainer = menuContainer.lastElementChild as HTMLElement | null
    if (!subMenuContainer || subMenuContainer === menuContainer.firstElementChild) {
        return
    }
    const menuTopOffset = menuContainer.getBoundingClientRect().top
    const subMenuHeight = subMenuContainer.offsetHeight
    const availableHeight = window.innerHeight - menuTopOffset
    let subMenuTopOffset = menuTopOffset
    if (subMenuHeight > availableHeight) {
        subMenuTopOffset = menuTopOffset - (subMenuHeight - availableHeight)
    }
    subMenuContainer.style.top = `${Math.max(HEADER_HEIGHT, subMenuTopOffset)}px`
}

const FLYOUT =
    'hidden min-w-45 ltr:pl-10 rtl:pr-10 pb-2 rounded-b-lg z-10 overflow-hidden ' +
    'group-[.sidebar-collapsed]/container:hidden! group-[.sidebar-collapsed]/container:fixed group-[.sidebar-collapsed]/container:ltr:left-17.5! group-[.sidebar-collapsed]/container:rtl:right-17.5! group-[.sidebar-collapsed]/container:p-0 group-[.sidebar-collapsed]/container:bg-surface group-[.sidebar-collapsed]/container:border group-[.sidebar-collapsed]/container:ltr:rounded-r-lg group-[.sidebar-collapsed]/container:rtl:rounded-l-lg group-[.sidebar-collapsed]/container:border-line-strong group-[.sidebar-collapsed]/container:rounded-none group-[.sidebar-collapsed]/container:shadow-lg group-[.sidebar-collapsed]/container:max-h-[calc(100vh-3.5rem)] group-[.sidebar-collapsed]/container:overflow-y-auto group-[.sidebar-collapsed]/container:group-hover/item:grid! group-[.sidebar-collapsed]/container:group-focus-within/item:grid! ' +
    'group-[.inactive]/item:hidden group-[.inactive]/item:fixed group-[.inactive]/item:ltr:left-67.5 group-[.inactive]/item:rtl:right-67.5 group-[.inactive]/item:p-0 group-[.inactive]/item:bg-surface group-[.inactive]/item:border group-[.inactive]/item:ltr:rounded-r-lg group-[.inactive]/item:rtl:rounded-l-lg group-[.inactive]/item:border-line-strong group-[.inactive]/item:rounded-none group-[.inactive]/item:shadow-lg group-[.inactive]/item:max-h-[calc(100vh-3.5rem)] group-[.inactive]/item:overflow-y-auto group-[.inactive]/item:group-hover/item:grid! group-[.inactive]/item:group-focus-within/item:grid! journal-scroll'

const SUB_LINK =
    'whitespace-nowrap py-1 hover:text-action dark:hover:bg-gray-950 ' +
    'group-[.sidebar-collapsed]/container:px-5 group-[.sidebar-collapsed]/container:py-2.5 group-[.inactive]/item:px-5 group-[.inactive]/item:py-2.5'
</script>

<template>
    <nav
        class="grid w-full"
        :class="variant === 'sidebar' ? 'gap-2' : 'gap-1.5 sm:gap-2'"
        :aria-label="$t('admin::app.components.layouts.a11y.menu')"
    >
        <div
            v-for="item in items"
            :key="item.key"
            class="group/item"
            :class="[variant === 'sidebar' ? 'px-4' : 'relative', item.active ? 'active' : 'inactive']"
            @mouseenter="adjustSubMenuPosition"
            @focusin="adjustSubMenuPosition"
        >
            <Link
                :href="item.url"
                :aria-current="current(item)"
                class="peer flex cursor-pointer items-center gap-2.5 p-1.5 hover:rounded-lg"
                :class="item.active ? 'rounded-lg bg-action' : 'hover:bg-gray-100 hover:dark:bg-gray-950'"
            >
                <span
                    class="text-2xl"
                    :class="[item.icon, item.active ? 'text-on-action' : '', variant === 'drawer' ? 'max-sm:text-xl' : '']"
                    aria-hidden="true"
                ></span>

                <p
                    class="whitespace-nowrap font-semibold text-gray-600 dark:text-gray-300"
                    :class="[
                        item.active ? 'text-on-action!' : '',
                        variant === 'sidebar' ? 'group-[.sidebar-collapsed]/container:sr-only' : 'text-sm sm:text-base',
                    ]"
                >
                    {{ item.name }}
                </p>
            </Link>

            <div
                v-if="item.children.length"
                :class="[
                    item.active ? 'grid! bg-gray-100 dark:bg-gray-950' : '',
                    variant === 'sidebar' ? FLYOUT : 'hidden min-w-45 rounded-b-lg pb-2 ltr:pl-8 rtl:pr-8 sm:ltr:pl-10 sm:rtl:pr-10',
                ]"
            >
                <template v-for="child in item.children" :key="child.key">
                    <Link
                        :href="child.url"
                        :aria-current="current(child)"
                        class="text-sm"
                        :class="[
                            child.children.length ? 'font-medium' : '',
                            child.active ? 'text-action dark:text-blue-300' : 'text-gray-600 dark:text-gray-300',
                            variant === 'sidebar' ? SUB_LINK : 'whitespace-nowrap py-1 hover:text-action max-sm:text-xs',
                        ]"
                    >
                        {{ child.name }}
                    </Link>

                    <div
                        v-if="child.children.length"
                        class="grid ltr:pl-4 rtl:pr-4"
                        :class="variant === 'sidebar' ? 'group-[.inactive]/item:pb-1 group-[.inactive]/item:ltr:pl-5 group-[.inactive]/item:rtl:pr-5 group-[.sidebar-collapsed]/container:pb-1 group-[.sidebar-collapsed]/container:ltr:pl-5 group-[.sidebar-collapsed]/container:rtl:pr-5' : ''"
                    >
                        <Link
                            v-for="grandchild in child.children"
                            :key="grandchild.key"
                            :href="grandchild.url"
                            :aria-current="current(grandchild)"
                            class="text-sm"
                            :class="[
                                grandchild.active ? 'text-action dark:text-blue-300' : 'text-gray-600 dark:text-gray-300',
                                variant === 'sidebar' ? SUB_LINK : 'whitespace-nowrap py-1 hover:text-action max-sm:text-xs',
                            ]"
                        >
                            {{ grandchild.name }}
                        </Link>
                    </div>
                </template>
            </div>
        </div>

        <!-- Help & Resources, always offered. -->
        <div class="my-1 border-t border-gray-200 dark:border-gray-800" :class="variant === 'sidebar' ? 'mx-4' : ''"></div>

        <div class="group/item" :class="variant === 'sidebar' ? 'px-4' : 'relative'">
            <Link
                :href="helpUrl"
                :aria-current="isHelpActive ? 'page' : undefined"
                class="flex cursor-pointer items-center gap-2.5 p-1.5 hover:rounded-lg"
                :class="isHelpActive ? 'rounded-lg bg-action' : 'hover:bg-gray-100 hover:dark:bg-gray-950'"
            >
                <svg
                    class="h-6 w-6 shrink-0"
                    :class="isHelpActive ? 'text-on-action' : 'text-gray-600 dark:text-gray-300'"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.8"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                >
                    <circle cx="12" cy="12" r="9"></circle>
                    <path d="M9.4 9.3a2.6 2.6 0 0 1 5.05.85c0 1.7-2.45 2.05-2.45 3.6"></path>
                    <path d="M12 17.2h.01"></path>
                </svg>

                <p
                    class="whitespace-nowrap font-semibold text-gray-600 dark:text-gray-300"
                    :class="[isHelpActive ? 'text-on-action!' : '', variant === 'sidebar' ? 'group-[.sidebar-collapsed]/container:sr-only' : 'text-sm sm:text-base']"
                >
                    {{ $t('admin::app.components.layouts.sidebar.help') }}
                </p>
            </Link>
        </div>
    </nav>
</template>
