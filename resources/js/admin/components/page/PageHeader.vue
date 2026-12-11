<!-- A screen's title row: an optional back link, the title, and the screen's actions. -->
<script setup lang="ts">
import { Link } from '@inertiajs/vue3'

defineProps<{ title: string; backUrl?: string; backLabel?: string }>()
</script>

<template>
    <div class="grid">
        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <div class="flex items-center gap-2.5">
                <Link
                    v-if="backUrl"
                    :href="backUrl"
                    class="icon-sort-left cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 rtl:icon-sort-right"
                    :aria-label="backLabel ?? $t('admin::app.account.edit.back-btn')"
                />
                <h1 class="py-3 text-xl font-bold text-gray-800 dark:text-white">{{ title }}</h1>
                <slot name="badges" />
            </div>

            <div class="flex items-center gap-x-2.5">
                <slot name="actions" />
            </div>
        </div>
        <slot name="below" />
    </div>
</template>
