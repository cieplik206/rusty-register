<!-- Ported from resources/views/admin/reporting/customers/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeReportingCustomersMostOrders from '../../../../admin/screens/reporting/customers/most-orders/Partial.vue'
import IncludeReportingCustomersMostReviews from '../../../../admin/screens/reporting/customers/most-reviews/Partial.vue'
import IncludeReportingCustomersMostSales from '../../../../admin/screens/reporting/customers/most-sales/Partial.vue'
import IncludeReportingCustomersTopCustomerGroups from '../../../../admin/screens/reporting/customers/top-customer-groups/Partial.vue'
import IncludeReportingCustomersTotalCustomers from '../../../../admin/screens/reporting/customers/total-customers/Partial.vue'
import VReportingFilters from '../../../../admin/screens/reporting/customers/index/VReportingFilters.vue'
</script>

<template>
    <Head :title="$t('admin::app.reporting.customers.index.title')" />

        <!-- Page Header -->
        <div class="mb-5 flex items-center justify-between gap-4 max-sm:flex-wrap">
            <div class="grid gap-1.5">
                <p class="pt-1.5 text-xl font-bold leading-6 text-gray-800 dark:text-white">
                    {{ $t('admin::app.reporting.customers.index.title') }}
    </p>
            </div>

            <!-- Actions -->
            <v-reporting-filters />
        </div>

        <!-- Customers Stats Vue Component -->
        <div class="flex flex-1 flex-col gap-4 max-xl:flex-auto">
            <!-- Customers Section -->
            <IncludeReportingCustomersTotalCustomers />
            <!-- Customers With Most Sales and Customers With Most Orders Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Customers With Most Sales Section -->
                <IncludeReportingCustomersMostSales />
                <!-- Customers With Most Orders Section -->
                <IncludeReportingCustomersMostOrders />
    </div>

            <!-- Top Customer Groups Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Top Customer Groups Section -->
                <IncludeReportingCustomersTopCustomerGroups />
                <!-- Customer with Most Reviews Section -->
                <IncludeReportingCustomersMostReviews />
    </div>
        </div>
</template>
