<!-- Ported from resources/views/admin/dashboard/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeDashboardOverAllDetails from '../../../admin/screens/dashboard/over-all-details/Partial.vue'
import IncludeDashboardStockThresholdProducts from '../../../admin/screens/dashboard/stock-threshold-products/Partial.vue'
import IncludeDashboardTodaysDetails from '../../../admin/screens/dashboard/todays-details/Partial.vue'
import IncludeDashboardTopCustomers from '../../../admin/screens/dashboard/top-customers/Partial.vue'
import IncludeDashboardTopSellingProducts from '../../../admin/screens/dashboard/top-selling-products/Partial.vue'
import IncludeDashboardTotalSales from '../../../admin/screens/dashboard/total-sales/Partial.vue'
import VDashboardFilters from '../../../admin/screens/dashboard/index/VDashboardFilters.vue'
</script>

<template>
    <Head :title="$t('admin::app.dashboard.index.title')" />

        <!-- User Details Section -->
        <div class="flex items-center justify-between gap-4 mb-5 max-sm:flex-wrap">
            <div class="grid gap-1.5">
                <p class="text-xl font-bold leading-normal! text-gray-800 dark:text-white">
                    {{ $t('admin::app.dashboard.index.user-name', { 'user_name': $authUser('admin')?.name }) }}
    </p>

                <p class="leading-normal! text-gray-600 dark:text-gray-300">
                    {{ $t('admin::app.dashboard.index.user-info') }}
    </p>
            </div>

            <!-- Actions -->
            <v-dashboard-filters />
        </div>

        <!-- Body Component -->
        <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
            <!-- Left Section -->
            <div class="flex flex-col flex-1 gap-8 max-xl:flex-auto">

                <!-- Overall Details -->
                <div class="flex flex-col gap-2">
                    <p class="text-base font-semibold text-gray-600 dark:text-gray-300">
                        {{ $t('admin::app.dashboard.index.overall-details') }}
    </p>

                    <!-- Over All Details Section -->
                    <IncludeDashboardOverAllDetails />
    </div>

                <!-- Todays Details -->
                <div class="flex flex-col gap-2">
                    <p class="text-base font-semibold text-gray-600 dark:text-gray-300">
                        {{ $t('admin::app.dashboard.index.today-details') }}
    </p>

                    <!-- Todays Details Section -->
                    <IncludeDashboardTodaysDetails />
    </div>

                <!-- Stock Threshold -->
                <div class="flex flex-col gap-2">
                    <p class="text-base font-semibold text-gray-600 dark:text-gray-300">
                        {{ $t('admin::app.dashboard.index.stock-threshold') }}
    </p>

                    <!-- Products List -->
                    <IncludeDashboardStockThresholdProducts />
    </div>

            </div>

            <!-- Right Section -->
            <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                <!-- First Component -->
                <p class="text-base font-semibold text-gray-600 dark:text-gray-300">
                    {{ $t('admin::app.dashboard.index.store-stats') }}
    </p>

                <!-- Store Stats -->
                <div class="bg-white rounded-sm box-shadow dark:bg-gray-900">
                    <!-- Total Sales Details -->
                    <IncludeDashboardTotalSales />
                    <!-- Top Selling Products -->
                    <IncludeDashboardTopSellingProducts />
                    <!-- Top Customers -->
                    <IncludeDashboardTopCustomers />
    </div>

            </div>
        </div>
</template>
