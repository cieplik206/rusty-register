<!-- Ported from resources/views/admin/settings/data-transfer/imports/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.settings.data-transfer.imports.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.settings.data-transfer.imports.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Create New Tax Rate Button -->
                <template v-if="$can('settings.data_transfer.imports.create')">
    <a :href="$route('admin.settings.data_transfer.imports.create')" class="primary-button">
                        {{ $t('admin::app.settings.data-transfer.imports.index.button-title') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.settings.data_transfer.imports.index')" />
</template>
