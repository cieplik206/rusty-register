<!-- Ported from resources/views/admin/sales/orders/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateOrder from '../../../../admin/screens/sales/orders/create/VCreateOrder.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.orders.create.title', { 'name': $str($page.props.customer?.name) })" />

        <!-- Title of the page -->

        <!-- Page Header -->
        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <div class="grid gap-1.5">
                <p
                    class="text-xl font-bold leading-6 text-gray-800 wrap-anywhere dark:text-white"

                >
                    {{ $t('admin::app.sales.orders.create.title', { 'name': $str($page.props.customer?.name) }) }}
    </p>
            </div>

            <!-- Back Button -->
            <a
                :href="$route('admin.sales.orders.index')"
                class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
            >
                {{ $t('admin::app.sales.orders.create.back-btn') }}
    </a>
        </div>

        <!-- Vue JS Component -->
        <v-create-order />
</template>
