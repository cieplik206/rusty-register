<!-- Ported from resources/views/admin/settings/taxes/rates/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.settings.taxes.rates.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.settings.taxes.rates.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Tax Rate Export -->
                <DataTableExport :src="$route('admin.settings.taxes.rates.index')" />
                <!-- Create New Tax Rate Button -->
                <template v-if="$can('settings.taxes.tax_rates.create')">
    <a :href="$route('admin.settings.taxes.rates.create')" class="primary-button">
                        {{ $t('admin::app.settings.taxes.rates.index.button-title') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.settings.taxes.rates.index')" ref="datagrid" />
</template>
