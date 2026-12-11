<!-- Ported from resources/views/admin/catalog/products/edit/types/booking/appointment.html -->
<script setup lang="ts">
import VAppointmentBooking from './VAppointmentBooking.vue'
</script>

<template>
    <!-- Vue Component -->
    <v-appointment-booking :bookingProduct="$page.props.bookingProduct ?? []" />
</template>
