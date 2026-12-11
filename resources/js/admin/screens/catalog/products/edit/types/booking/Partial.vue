<!-- Ported from resources/views/admin/catalog/products/edit/types/booking.html -->
<script setup lang="ts">
import IncludeCatalogProductsEditTypesBookingEmptyInfo from './empty-info/Partial.vue'
import IncludeCatalogProductsEditTypesBookingSlots from './slots/Partial.vue'
import VBookingInformation from './VBookingInformation.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
import './Partial.view.js'
</script>

<template>
    <!-- Vue Component -->
    <v-booking-information />

        <!-- Slots component Included -->
        <IncludeCatalogProductsEditTypesBookingSlots :scope="{ bookingTypes: (['default', 'appointment', 'event', 'rental', 'table']), dateMin: (partialScope.bookingDateMin) }" />
        <!-- Empty Info Page Included -->
        <IncludeCatalogProductsEditTypesBookingEmptyInfo :scope="{ bookingTypes: (['default', 'appointment', 'event', 'rental', 'table']), dateMin: (partialScope.bookingDateMin) }" />
</template>
