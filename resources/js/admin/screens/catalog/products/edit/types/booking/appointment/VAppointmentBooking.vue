<!-- `v-appointment-booking`, ported from resources/views/admin/catalog/products/edit/types/booking/appointment.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $truthy } from '@admin/runtime'
import VSlots from '../slots/VSlots.vue'

export default defineComponent({
    name: 'VAppointmentBooking',
    components: { VSlots },

    props: ['bookingProduct'],

    data() {
        return {
            appointment_booking: (($truthy($props().bookingProduct) && $truthy($props().bookingProduct?.appointment_slot) ? $props().bookingProduct?.appointment_slot : { 'duration': 45, 'break_time': 15, 'same_slot_all_days': 1, 'allow_slot_overlap': 0, 'slots': [] }))
        }
    },
})
</script>

<template>
            <!-- Slot Duration -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.appointment.slot-duration') }}
    </FormLabel>
                <FormControl type="text" name="booking[duration]" rules="required|min_value:1" v-model="appointment_booking.duration" :label="$t('admin::app.catalog.products.edit.types.booking.appointment.slot-duration')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.appointment.slot-duration')" />
                <FormError control-name="booking[duration]" />
    </FormField>
            <!-- Break Time -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.appointment.break-duration') }}
    </FormLabel>
                <FormControl type="text" name="booking[break_time]" rules="required|min_value:1" v-model="appointment_booking.break_time" :label="$t('admin::app.catalog.products.edit.types.booking.appointment.break-duration')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.appointment.break-duration')" />
                <FormError control-name="booking[break_time]" />
    </FormField>
            <!-- Same slot for all days -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.appointment.same-slot-for-all-days.title') }}
    </FormLabel>
                <FormControl type="select" name="booking[same_slot_all_days]" rules="required" v-model="appointment_booking.same_slot_all_days" :label="$t('admin::app.catalog.products.edit.types.booking.appointment.same-slot-for-all-days.title')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.appointment.same-slot-for-all-days.title')">
                    <option value="1">
                        {{ $t('admin::app.catalog.products.edit.types.booking.appointment.same-slot-for-all-days.yes') }}
    </option>

                    <option value="0">
                        {{ $t('admin::app.catalog.products.edit.types.booking.appointment.same-slot-for-all-days.no') }}
    </option>
                </FormControl>
                <FormError control-name="booking[same_slot_all_days]" />
    </FormField>
            <!-- Allow Slot Overlap -->
            <FormField class="w-full">
                <FormLabel>
                    {{ $t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.title') }}
    </FormLabel>
                <FormControl type="select" name="booking[allow_slot_overlap]" v-model="appointment_booking.allow_slot_overlap" :label="$t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.title')">
                    <option value="0">
                        {{ $t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.no') }}
    </option>

                    <option value="1">
                        {{ $t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.yes') }}
    </option>
                </FormControl>
    </FormField>
            <!-- Slots Vue Component -->
            <v-slots
                :booking-product="appointment_booking"
                :booking-type="'appointment_slot'"
                :same-slot-all-days="appointment_booking.same_slot_all_days"
                :allow-slot-overlap="appointment_booking.allow_slot_overlap"
                :min-slot-minutes="appointment_booking.duration"
            >
            </v-slots>
</template>
