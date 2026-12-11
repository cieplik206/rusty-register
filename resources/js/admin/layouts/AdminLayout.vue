<!--
    The signed-in admin's frame, ported from resources/views/admin/components/layouts/{index,
    header/index,sidebar/index}.html: the header, the sidebar (a drawer below `lg`), the flash
    messages, the shared confirmation dialog and the command palette around the page.

    Inertia keeps this layout mounted between visits, so the sidebar's state and the drawer survive
    navigation; the menu itself is re-read from each response's `panel.menu`.
-->
<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3'
import { computed, onBeforeUnmount, ref } from 'vue'

import { $asset, $emitter, $route, $storageUrl, $t, $can, panel } from '@admin/runtime'
import VCommandPalette from '../components/internal/command-palette/VCommandPalette.vue'
import VMegaSearch from '../components/internal/layouts/header/VMegaSearch.vue'
import Notifications from './Notifications.vue'
import SidebarNav from './SidebarNav.vue'

const p = computed(() => panel())

/* -- Dark mode, remembered in the `dark_mode` cookie as before. ------------------------------ */

const dark = ref(p.value.ui.dark)

function setCookie(name: string, value: string): void {
    const expires = new Date()
    expires.setMonth(expires.getMonth() + 1)
    document.cookie = `${name}=${value}; path=/; expires=${expires.toUTCString()}`
}

function toggleDark(): void {
    dark.value = !dark.value
    setCookie('dark_mode', dark.value ? '1' : '0')
    document.documentElement.classList.toggle('dark', dark.value)
    $emitter.emit('change-theme', dark.value ? 'dark' : 'light')
}

const logo = computed(() => {
    const custom = p.value.core.configs['general.design.admin_logo.logo_image'] as string | null | undefined
    if (custom) {
        return $storageUrl(custom)
    }
    return $asset(dark.value ? 'images/dark-logo.svg' : 'images/logo.svg')
})

/* -- The sidebar, collapsed state in the `sidebar_collapsed` cookie. --------------------------- */

const collapsed = ref(p.value.ui.sidebar_collapsed)

function toggleSidebar(): void {
    collapsed.value = !collapsed.value
    setCookie('sidebar_collapsed', collapsed.value ? '1' : '0')
}

/* -- The mobile menu drawer. ------------------------------------------------------------------- */

const menuDrawer = ref<{ open(): void; close(): void } | null>(null)
const menuOpen = ref(false)

const stopClosingMenu = router.on('navigate', () => {
    if (menuOpen.value) {
        menuDrawer.value?.close()
    }
})
onBeforeUnmount(stopClosingMenu)

const profilePosition = computed(() => 'bottom-' + (p.value.ui.direction === 'rtl' ? 'left' : 'right'))
const initial = computed(() => (p.value.admin?.name ?? '').slice(0, 1))

/* -- Logging out sends the form the Blade layout sent: a DELETE with the CSRF token. --------- */

const logoutForm = ref<HTMLFormElement | null>(null)

function logout(event: Event): void {
    event.preventDefault()
    logoutForm.value?.submit()
}

const poweredBy = computed(() =>
    $t('admin::app.components.layouts.powered-by.description', {
        bagisto: '<a class="text-link hover:underline" href="https://bagisto.com/en/">Bagisto</a>',
        webkul: '<a class="text-link hover:underline" href="https://webkul.com/">Webkul</a>',
    }),
)
</script>

<template>
    <div class="h-full">
        <a
            href="#admin-main"
            class="sr-only z-120 rounded-md bg-surface px-3 py-2 text-fg focus:not-sr-only focus:fixed focus:top-2 focus:ltr:left-2 focus:rtl:right-2"
        >
            {{ $t('admin::app.components.layouts.a11y.skip-to-content') }}
        </a>

        <FlashGroup />
        <ConfirmDialog />
        <VCommandPalette />

        <header class="sticky top-0 z-50 flex items-center justify-between border-b bg-white px-2 py-2 dark:border-gray-800 dark:bg-gray-900 sm:px-4 sm:py-2.5">
            <div class="flex min-w-0 items-center gap-1 sm:gap-1.5">
                <!-- Menu button, below `lg` where the sidebar is a drawer. -->
                <button
                    type="button"
                    class="icon-menu cursor-pointer rounded-md p-1.5 text-xl hover:bg-gray-100 dark:hover:bg-gray-950 lg:hidden sm:text-2xl"
                    :aria-label="$t('admin::app.components.layouts.a11y.open-menu')"
                    aria-controls="admin-menu-drawer"
                    :aria-expanded="menuOpen ? 'true' : 'false'"
                    @click="menuDrawer?.open()"
                ></button>

                <Link :href="$route('admin.dashboard.index')" class="shrink-0" :aria-label="$t('admin::app.components.layouts.a11y.logo')">
                    <img id="logo-image" class="h-8 w-auto sm:h-10" :src="logo" :alt="p.app.name" />
                </Link>

                <VMegaSearch class="hidden sm:block" />
            </div>

            <div class="flex items-center gap-1 sm:gap-2.5">
                <button
                    type="button"
                    class="cursor-pointer rounded-md p-1.5 text-xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 sm:text-2xl"
                    :class="dark ? 'icon-light' : 'icon-dark'"
                    :aria-label="$t(dark ? 'admin::app.components.layouts.a11y.light-mode' : 'admin::app.components.layouts.a11y.dark-mode')"
                    :aria-pressed="dark ? 'true' : 'false'"
                    @click="toggleDark"
                ></button>

                <a :href="$route('shop.home.index')" target="_blank" class="hidden rounded-md sm:flex">
                    <span
                        class="icon-store cursor-pointer rounded-md p-1.5 text-xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 sm:text-2xl"
                        :title="$t('admin::app.components.layouts.header.visit-shop')"
                    ></span>
                    <span class="sr-only">{{ $t('admin::app.components.layouts.header.visit-shop') }}</span>
                </a>

                <Notifications v-if="$can('sales.orders')" />

                <Dropdown :position="profilePosition" :slot-attrs="{ content: { class: 'p-0!' } }">
                    <template #toggle>
                        <button
                            v-if="p.admin?.image"
                            type="button"
                            class="flex h-8 w-8 cursor-pointer overflow-hidden rounded-full hover:opacity-80 focus:opacity-80 sm:h-9 sm:w-9"
                            :aria-label="$t('admin::app.components.layouts.a11y.account-menu')"
                        >
                            <img :src="p.admin.image_url ?? ''" class="h-full w-full object-cover" alt="" />
                        </button>
                        <button
                            v-else
                            type="button"
                            class="flex h-8 w-8 cursor-pointer items-center justify-center rounded-full bg-blue-400 text-xs font-semibold leading-6 text-white transition-all hover:bg-blue-500 focus:bg-blue-500 sm:h-9 sm:w-9 sm:text-sm"
                            :aria-label="$t('admin::app.components.layouts.a11y.account-menu')"
                        >
                            {{ initial }}
                        </button>
                    </template>

                    <template #content>
                        <div class="flex items-center gap-1.5 border border-b-gray-300 px-4 py-2 dark:border-gray-800 sm:px-5 sm:py-2.5">
                            <img v-if="p.ui.bagisto_logo_url" :src="p.ui.bagisto_logo_url" class="sm:h-6 sm:w-6" width="20" height="20" alt="" />

                            <p class="text-xs text-gray-400 sm:text-sm">
                                {{ $t('admin::app.components.layouts.header.app-version', { version: 'v' + p.core.version }) }}
                            </p>
                        </div>

                        <div class="grid gap-1 pb-2.5">
                            <Link
                                class="cursor-pointer px-4 py-2 text-sm text-gray-800 hover:bg-gray-100 dark:text-white dark:hover:bg-gray-950 sm:px-5 sm:text-base"
                                :href="$route('admin.account.edit')"
                            >
                                {{ $t('admin::app.components.layouts.header.my-account') }}
                            </Link>

                            <form ref="logoutForm" id="adminLogout" method="POST" :action="$route('admin.session.destroy')" class="hidden">
                                <input type="hidden" name="_token" :value="p.csrf_token" />
                                <input type="hidden" name="_method" value="DELETE" />
                            </form>

                            <a
                                class="cursor-pointer px-4 py-2 text-sm text-gray-800 hover:bg-gray-100 dark:text-white dark:hover:bg-gray-950 sm:px-5 sm:text-base"
                                :href="$route('admin.session.destroy')"
                                @click="logout"
                            >
                                {{ $t('admin::app.components.layouts.header.logout') }}
                            </a>
                        </div>
                    </template>
                </Dropdown>
            </div>
        </header>

        <!-- The menu below `lg`. -->
        <Drawer
            id="admin-menu-drawer"
            ref="menuDrawer"
            position="left"
            width="270px"
            :slot-attrs="{ content: { class: 'p-3 sm:p-4' } }"
            :aria-label="$t('admin::app.components.layouts.a11y.menu')"
            @open="menuOpen = true"
            @close="menuOpen = false"
        >
            <template #header>
                <div class="flex items-center justify-between">
                    <img :src="logo" class="h-8 w-auto sm:h-10" :alt="p.app.name" />
                </div>
            </template>

            <template #content>
                <div class="journal-scroll h-[calc(100vh-100px)] overflow-auto">
                    <SidebarNav variant="drawer" />
                </div>
            </template>
        </Drawer>

        <div
            class="group/container flex flex-col gap-0 lg:flex-row lg:gap-4"
            :class="collapsed ? 'sidebar-collapsed' : 'sidebar-not-collapsed'"
        >
            <div class="w-full lg:fixed lg:left-0 lg:top-15.5 lg:z-10 lg:w-auto rtl:lg:left-auto rtl:lg:right-0">
                <div class="fixed top-14 z-10 h-full w-67.5 bg-white pt-4 shadow-[0px_8px_10px_0px_rgba(0,0,0,0.2)] transition-all duration-300 group-[.sidebar-collapsed]/container:w-17.5 dark:bg-gray-900 max-lg:hidden">
                    <div class="journal-scroll h-[calc(100vh-100px)] overflow-auto group-[.sidebar-collapsed]/container:overflow-visible">
                        <SidebarNav variant="sidebar" />
                    </div>

                    <button
                        type="button"
                        class="fixed bottom-0 w-full cursor-pointer border-t border-gray-200 bg-white px-4 transition-all duration-300 hover:bg-gray-100 dark:border-gray-800 dark:bg-gray-900 dark:hover:bg-gray-950"
                        :class="collapsed ? 'max-w-17.5' : 'max-w-67.5'"
                        :aria-label="$t(collapsed ? 'admin::app.components.layouts.a11y.expand-sidebar' : 'admin::app.components.layouts.a11y.collapse-sidebar')"
                        :aria-expanded="collapsed ? 'false' : 'true'"
                        @click="toggleSidebar"
                    >
                        <span class="flex items-center gap-2.5 p-1.5">
                            <span
                                class="icon-collapse text-2xl transition-all"
                                :class="collapsed ? 'ltr:rotate-180 rtl:rotate-0' : 'ltr:rotate-0 rtl:rotate-180'"
                                aria-hidden="true"
                            ></span>
                        </span>
                    </button>
                </div>
            </div>

            <div class="flex min-h-[calc(100vh-62px)] max-w-full min-w-0 flex-1 flex-col bg-white px-2 pt-3 transition-all duration-300 dark:bg-gray-950 sm:px-4 lg:px-4 lg:pt-3 lg:ltr:pl-71.5 lg:rtl:pr-71.5 lg:group-[.sidebar-collapsed]/container:ltr:pl-21.25 lg:group-[.sidebar-collapsed]/container:rtl:pr-21.25">
                <main id="admin-main" tabindex="-1" class="pb-4 outline-none lg:pb-6">
                    <div class="w-full overflow-x-hidden">
                        <slot />
                    </div>
                </main>

                <div class="mt-auto">
                    <div class="border-t bg-white py-2 text-center text-xs dark:border-gray-800 dark:bg-gray-900 dark:text-white sm:text-sm" v-html="poweredBy"></div>
                </div>
            </div>
        </div>
    </div>
</template>
