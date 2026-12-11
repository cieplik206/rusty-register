<!-- Ported from resources/views/admin/reporting/sales/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeReportingSalesAbandonedCarts from '../../../../admin/screens/reporting/sales/abandoned-carts/Partial.vue'
import IncludeReportingSalesAverageOrderValue from '../../../../admin/screens/reporting/sales/average-order-value/Partial.vue'
import IncludeReportingSalesPurchaseFunnel from '../../../../admin/screens/reporting/sales/purchase-funnel/Partial.vue'
import IncludeReportingSalesSalesByCoupon from '../../../../admin/screens/reporting/sales/sales-by-coupon/Partial.vue'
import IncludeReportingSalesShippingCollected from '../../../../admin/screens/reporting/sales/shipping-collected/Partial.vue'
import IncludeReportingSalesTaxCollected from '../../../../admin/screens/reporting/sales/tax-collected/Partial.vue'
import IncludeReportingSalesTopPaymentMethods from '../../../../admin/screens/reporting/sales/top-payment-methods/Partial.vue'
import IncludeReportingSalesTotalOrders from '../../../../admin/screens/reporting/sales/total-orders/Partial.vue'
import IncludeReportingSalesTotalRefunds from '../../../../admin/screens/reporting/sales/total-refunds/Partial.vue'
import IncludeReportingSalesTotalSales from '../../../../admin/screens/reporting/sales/total-sales/Partial.vue'
import VReportingFilters from '../../../../admin/screens/reporting/sales/index/VReportingFilters.vue'
</script>

<template>
    <Head :title="$t('admin::app.reporting.sales.index.title')" />

        <!-- Page Header -->
        <div class="mb-5 flex items-center justify-between gap-4 max-sm:flex-wrap">
            <!-- Title -->
            <div class="flex gap-1.5">
                <p class="pt-1.5 text-xl font-bold leading-6 text-gray-800 dark:text-white">
                    {{ $t('admin::app.reporting.sales.index.title') }}
    </p>
            </div>

            <!-- Actions -->
            <v-reporting-filters />
        </div>

        <!-- Sales Stats Vue Component -->
        <div class="flex flex-1 flex-col gap-4 max-xl:flex-auto">
            <!-- Sales Section -->
            <IncludeReportingSalesTotalSales />
            <!-- Purchase Funnel and Abandoned Carts Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Purchase Funnel Section -->
                <IncludeReportingSalesPurchaseFunnel />
                <!-- Abandoned Carts Section -->
                <IncludeReportingSalesAbandonedCarts />
    </div>

            <!-- Total Orders and Average Order Value Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Total Orders Section -->
                <IncludeReportingSalesTotalOrders />
                <!-- Average Order Value Section -->
                <IncludeReportingSalesAverageOrderValue />
    </div>

            <!-- Tax Collected and Shipping Collected Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Tax Collected Section -->
                <IncludeReportingSalesTaxCollected />
                <!-- Shipping Collected Section -->
                <IncludeReportingSalesShippingCollected />
    </div>

            <!-- Refunds and Top Payment Methods Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Refunds Section -->
                <IncludeReportingSalesTotalRefunds />
                <!-- Top Payment Methods Section -->
                <IncludeReportingSalesTopPaymentMethods />
    </div>

            <!-- Sales By Coupon Section -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <IncludeReportingSalesSalesByCoupon />
    </div>
        </div>
</template>
