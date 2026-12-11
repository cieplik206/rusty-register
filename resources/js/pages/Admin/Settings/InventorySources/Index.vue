<!-- Ported from resources/views/admin/settings/inventory-sources/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.settings.inventory-sources.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.settings.inventory-sources.index.title') }}
    </p>

            <!-- Create Button -->
            <template v-if="$can('settings.inventory_sources.create')">
    <a :href="$route('admin.settings.inventory_sources.create')">
                    <div class="primary-button">
                        {{ $t('admin::app.settings.inventory-sources.index.create-btn') }}
    </div>
                </a>
            </template>
    </div>

        <DataTable :src="$route('admin.settings.inventory_sources.index')" />
</template>
