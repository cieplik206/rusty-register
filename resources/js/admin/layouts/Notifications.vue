<!--
    The header's notification menu, ported by hand from
    resources/views/admin/components/layouts/header/index.html (`v-notifications`): the five latest
    unread order notifications, refetched when the broadcaster reports a change.
-->
<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'

import { $axios, $emitter, $route, $t, panel } from '@admin/runtime'

type Notification = {
    order_id: number
    order: { id: number; status: string; datetime: string }
}

const notifications = ref<Notification[]>([])
const totalUnRead = ref(0)

const position = computed(() => 'bottom-' + (panel().ui.direction === 'rtl' ? 'left' : 'right'))

const statuses = ['pending', 'canceled', 'closed', 'completed', 'processing', 'pending_payment']
const orderTypeMessages = computed(() =>
    Object.fromEntries(
        statuses.map((status) => [
            status,
            $t(`admin::app.notifications.order-status-messages.${status.replace('_', '-')}`),
        ]),
    ),
)

const notificationStatusIcon: Record<string, string> = {
    pending: 'icon-information rounded-full bg-amber-100 text-2xl text-amber-600 dark:text-amber-600!',
    closed: 'icon-repeat rounded-full bg-red-100 text-2xl text-red-600 dark:text-red-600!',
    completed: 'icon-done rounded-full bg-blue-100 text-2xl text-blue-600 dark:text-blue-600!',
    canceled: 'icon-close rounded-full bg-red-100 text-2xl text-red-600 dark:text-red-600!',
    processing: 'icon-sort-right rounded-full bg-green-100 text-2xl text-green-600 dark:text-green-600!',
}

function getNotification(): void {
    $axios
        .get($route('admin.notification.get_notification'), { params: { limit: 5, read: 0 } })
        .then((response) => {
            notifications.value = response.data.search_results.data
            totalUnRead.value = response.data.total_unread
        })
        .catch(() => {})
}

function readAll(): void {
    $axios
        .post($route('admin.notification.read_all'))
        .then((response) => {
            notifications.value = response.data.search_results.data
            totalUnRead.value = response.data.total_unread
            $emitter.emit('add-flash', { type: 'success', message: response.data.success_message })
        })
        .catch(() => {})
}

onMounted(() => {
    getNotification()
    const echo = (window as unknown as { Echo?: { private(channel: string): { listen(e: string, f: () => void): unknown } } }).Echo
    if (echo) {
        const channel = echo.private('admin.notifications') as { listen(e: string, f: () => void): typeof channel }
        channel.listen('.create-notification', getNotification).listen('.update-notification', getNotification)
    }
})

function viewed(orderId: number): string {
    return $route('admin.notification.viewed_notification', { orderId })
}
</script>

<template>
    <Dropdown :position="position" :slot-attrs="{ content: { class: 'min-w-62.5 max-w-62.5 p-0!' } }">
        <template #toggle>
            <button
                type="button"
                class="relative flex rounded-md"
                :aria-label="$t('admin::app.components.layouts.header.notifications')"
            >
                <span
                    class="icon-notification text-red cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950"
                    :title="$t('admin::app.components.layouts.header.notifications')"
                    aria-hidden="true"
                ></span>

                <span
                    v-if="totalUnRead"
                    class="absolute -top-2 flex h-5 min-w-5 cursor-pointer items-center justify-center rounded-full bg-blue-600 p-1.5 text-[10px] font-semibold leading-2.25 text-white ltr:left-5 rtl:right-5"
                >
                    {{ totalUnRead }}
                </span>
            </button>
        </template>

        <template #content>
            <div class="border-b p-3 text-base font-semibold text-gray-600 dark:border-gray-800 dark:text-gray-300">
                {{ $t('admin::app.notifications.title', { read: 0 }) }}
            </div>

            <div class="grid">
                <a
                    v-for="notification in notifications"
                    :key="notification.order_id"
                    class="flex items-start gap-1.5 border-b p-3 last:border-b-0 hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950"
                    :href="viewed(notification.order_id)"
                >
                    <span
                        v-if="notification.order.status in notificationStatusIcon"
                        class="h-fit"
                        :class="notificationStatusIcon[notification.order.status]"
                    ></span>

                    <div class="grid">
                        <p class="text-gray-800 dark:text-white">
                            #{{ notification.order.id }}
                            {{ orderTypeMessages[notification.order.status] }}
                        </p>

                        <p class="text-xs text-gray-600 dark:text-gray-300">
                            {{ notification.order.datetime }}
                        </p>
                    </div>
                </a>
            </div>

            <div class="flex h-11.75 justify-between gap-1.5 border-t px-6 py-4 dark:border-gray-800">
                <a
                    :href="$route('admin.notification.index')"
                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                >
                    {{ $t('admin::app.notifications.view-all') }}
                </a>

                <button
                    v-if="notifications.length"
                    type="button"
                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                    @click="readAll()"
                >
                    {{ $t('admin::app.notifications.read-all') }}
                </button>
            </div>
        </template>
    </Dropdown>
</template>
