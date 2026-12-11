<!-- Ported from resources/views/admin/sales/bookings/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VBookingProducts from '../../../../admin/screens/sales/bookings/index/VBookingProducts.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.booking.index.title')" />

        <!-- Page Title -->

        <v-booking-products />
</template>

<style>
/* ============================================
   Bagisto Booking Calendar — modern theme
   ============================================ */
.calendar-container {
    min-height: 640px;
}

.bagisto-calendar.vuecal {
    box-shadow: none;
    border-radius: 0.5rem;
    background: transparent;
    color: #1F2937;
}

.dark .bagisto-calendar.vuecal {
    color: #E5E7EB;
}

/* Title bar */
.bagisto-calendar .vuecal__title-bar {
    background-color: transparent;
    border-bottom: 1px solid #E5E7EB;
    color: #1F2937;
    padding: 0.5rem 0.25rem;
    min-height: 52px;
}

.dark .bagisto-calendar .vuecal__title-bar {
    border-bottom-color: #374151;
    color: #F3F4F6;
}

.bagisto-calendar .vuecal__title-bar .vuecal__title {
    width: fit-content;
    font-size: 1rem;
    font-weight: 600;
    letter-spacing: -0.01em;
}

/* Heading row (weekdays) */
.bagisto-calendar .vuecal__heading {
    height: 100%;
    border: none;
}

.bagisto-calendar .weekday-label {
    display: grid;
    height: fit-content;
    justify-content: left;
    text-align: left;
    padding: 10px 16px;
    row-gap: 2px;
}

.bagisto-calendar .weekday-label .full,
.bagisto-calendar .weekday-label .small,
.bagisto-calendar .weekday-label .xsmall {
    font-size: 11px;
    font-weight: 600;
    color: #6B7280;
    text-transform: uppercase;
    letter-spacing: 0.05em;
}

.dark .bagisto-calendar .weekday-label .full,
.dark .bagisto-calendar .weekday-label .small,
.dark .bagisto-calendar .weekday-label .xsmall {
    color: #9CA3AF;
}

.bagisto-calendar .weekday-label span {
    font-size: 22px;
    font-weight: 600;
    text-transform: uppercase;
    color: #1F2937;
    letter-spacing: -0.02em;
}

.dark .bagisto-calendar .weekday-label span {
    color: #F3F4F6;
}

/* Today highlighting */
.bagisto-calendar .vuecal__cell--today,
.bagisto-calendar .vuecal__cell--current {
    background-color: rgba(59, 130, 246, 0.04);
}

.dark .bagisto-calendar .vuecal__cell--today,
.dark .bagisto-calendar .vuecal__cell--current {
    background-color: rgba(59, 130, 246, 0.08);
}

.bagisto-calendar .vuecal__heading.today .weekday-label span {
    color: #2563EB;
}

.dark .bagisto-calendar .vuecal__heading.today .weekday-label span {
    color: #60A5FA;
}

/* Time column */
.bagisto-calendar .vuecal__time-column {
    color: #9CA3AF;
    font-size: 11px;
}

.dark .bagisto-calendar .vuecal__time-column {
    color: #6B7280;
}

/* Cell borders */
.bagisto-calendar .vuecal__cell,
.bagisto-calendar .vuecal__cell-split {
    border-color: #F3F4F6;
}

.dark .bagisto-calendar .vuecal__cell,
.dark .bagisto-calendar .vuecal__cell-split {
    border-color: #374151;
}

.bagisto-calendar .vuecal__time-cell-line:before {
    border-color: #F3F4F6;
}

.dark .bagisto-calendar .vuecal__time-cell-line:before {
    border-color: #374151;
}

.bagisto-calendar .vuecal__weekdays-headings {
    border-bottom: 1px solid #E5E7EB;
}

.dark .bagisto-calendar .vuecal__weekdays-headings {
    border-bottom-color: #374151;
}

/* Now line */
.bagisto-calendar .vuecal__now-line {
    color: #EF4444;
}

.bagisto-calendar .vuecal__now-line:before {
    border-top-color: #EF4444;
}

/* Event reset (we use our own styled slot) */
.bagisto-calendar .vuecal__event {
    background: transparent;
    box-shadow: none;
    color: inherit;
    border-radius: 0.375rem;
    overflow: hidden;
}

.bagisto-calendar .vuecal__event:focus {
    outline: none;
}

/* Arrow buttons spacing */
.bagisto-calendar .vuecal__arrow {
    cursor: pointer;
}
</style>
