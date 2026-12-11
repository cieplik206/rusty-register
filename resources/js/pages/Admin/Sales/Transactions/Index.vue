<!-- Ported from resources/views/admin/sales/transactions/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateTransactionForm from '../../../../admin/screens/sales/transactions/index/VCreateTransactionForm.vue'
import VTransactionDrawer from '../../../../admin/screens/sales/transactions/index/VTransactionDrawer.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.transactions.index.title')" />

        <!-- Page Title -->

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.sales.transactions.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">

                <!-- Export Modal -->
                <DataTableExport :src="$route('admin.sales.transactions.index')" />
                <v-create-transaction-form />
            </div>
        </div>

        <v-transaction-drawer ref="transactionDrawer"/>

        <!-- Transaction View Component -->
</template>
