<!-- Ported from resources/views/admin/sales/eu-withdrawals/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.eu-withdrawal.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="py-3 text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.eu-withdrawal.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <DataTableExport :src="$route('admin.sales.eu_withdrawals.index')" />
    </div>
        </div>

        <DataTable :src="$route('admin.sales.eu_withdrawals.index')" />
</template>
