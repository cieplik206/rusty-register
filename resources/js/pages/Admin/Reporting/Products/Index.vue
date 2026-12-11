<!-- Ported from resources/views/admin/reporting/products/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeReportingProductsLastSearchTerms from '../../../../admin/screens/reporting/products/last-search-terms/Partial.vue'
import IncludeReportingProductsMostReviews from '../../../../admin/screens/reporting/products/most-reviews/Partial.vue'
import IncludeReportingProductsSoldQuantities from '../../../../admin/screens/reporting/products/sold-quantities/Partial.vue'
import IncludeReportingProductsTopSearchTerms from '../../../../admin/screens/reporting/products/top-search-terms/Partial.vue'
import IncludeReportingProductsTopSellingByQuantity from '../../../../admin/screens/reporting/products/top-selling-by-quantity/Partial.vue'
import IncludeReportingProductsTopSellingByRevenue from '../../../../admin/screens/reporting/products/top-selling-by-revenue/Partial.vue'
import IncludeReportingProductsWishlistProducts from '../../../../admin/screens/reporting/products/wishlist-products/Partial.vue'
import VReportingFilters from '../../../../admin/screens/reporting/products/index/VReportingFilters.vue'
</script>

<template>
    <Head :title="$t('admin::app.reporting.products.index.title')" />

        <!-- Page Header -->
        <div class="mb-5 flex items-center justify-between gap-4 max-sm:flex-wrap">
            <div class="grid gap-1.5">
                <p class="pt-1.5 text-xl font-bold leading-6 text-gray-800 dark:text-white">
                    {{ $t('admin::app.reporting.products.index.title') }}
    </p>
            </div>

            <!-- Actions -->
            <v-reporting-filters />
        </div>

        <!-- Products Stats Vue Component -->
        <div class="flex flex-1 flex-col gap-4 max-xl:flex-auto">
            <!-- Total Sold Quantities and Products Added to Wishlist Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Total Sold Quantities Section -->
                <IncludeReportingProductsSoldQuantities />
                <!-- Products Added to Wishlist Section -->
                <IncludeReportingProductsWishlistProducts />
    </div>

            <!-- Top Selling Products By Revenue and Top Selling Products By Quantity Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Top Selling Products By Revenue Section -->
                <IncludeReportingProductsTopSellingByRevenue />
                <!-- Top Selling Products By Quantity Section -->
                <IncludeReportingProductsTopSellingByQuantity />
    </div>

            <!-- Products With Most Reviews Section -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Products With Most Reviews Section -->
                <IncludeReportingProductsMostReviews />
    </div>

            <!-- Last Search Terms and Top Search Terms Sections Container -->
            <div class="flex flex-col justify-between gap-4 flex-1 [&>*]:flex-1 md:flex-row">
                <!-- Last Search Terms Section -->
                <IncludeReportingProductsLastSearchTerms />
                <!-- Top Search Terms Section -->
                <IncludeReportingProductsTopSearchTerms />
    </div>
        </div>
</template>
