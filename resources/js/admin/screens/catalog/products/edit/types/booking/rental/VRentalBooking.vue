<!-- `v-rental-booking`, ported from resources/views/admin/catalog/products/edit/types/booking/rental.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $truthy } from '@admin/runtime'
import VSlots from '../slots/VSlots.vue'

export default defineComponent({
    name: 'VRentalBooking',
    components: { VSlots },

    props: ['bookingProduct'],

    data() {
        return {
            rental_booking: (($truthy($props().bookingProduct) && $truthy($props().bookingProduct?.rental_slot))) ? ($props().bookingProduct?.rental_slot) : {
                renting_type: 'daily',

                daily_price: '',

                hourly_price: '',

                same_slot_all_days: 1,

                slots: [],
            }
        }
    },
})
</script>

<template>
            <!-- Renting Type -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.rental.title') }}
    </FormLabel>
                <FormControl type="select" name="booking[renting_type]" rules="required" v-model="rental_booking.renting_type" :label="$t('admin::app.catalog.products.edit.types.booking.rental.title')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.rental.title')">
                    <option value="daily">
                        {{ $t('admin::app.catalog.products.edit.types.booking.rental.daily') }}
    </option>

                    <option value="hourly">
                        {{ $t('admin::app.catalog.products.edit.types.booking.rental.hourly') }}
    </option>

                    <option value="daily_hourly">
                        {{ $t('admin::app.catalog.products.edit.types.booking.rental.daily-hourly') }}
    </option>
                </FormControl>
                <FormError control-name="booking[renting_type]" />
    </FormField>
            <!-- Daily Price -->
            <FormField class="w-full" v-if="rental_booking.renting_type == 'daily' || rental_booking.renting_type == 'daily_hourly'">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.rental.daily-price') }}
    </FormLabel>
                <FormControl type="text" name="booking[daily_price]" rules="required" v-model="rental_booking.daily_price" :label="$t('admin::app.catalog.products.edit.types.booking.rental.daily-price')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.rental.daily-price')" />
                <FormError control-name="booking[renting_type]" />
    </FormField>
            <!-- Hourly Price -->
            <FormField class="w-full" v-if="rental_booking.renting_type == 'hourly' || rental_booking.renting_type == 'daily_hourly'">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.rental.hourly-price') }}
    </FormLabel>
                <FormControl type="text" name="booking[hourly_price]" rules="required" v-model="rental_booking.hourly_price" :label="$t('admin::app.catalog.products.edit.types.booking.rental.hourly-price')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.rental.hourly-price')" />
                <FormError control-name="booking[hourly_price]" />
    </FormField>
            <div v-if="rental_booking.renting_type == 'hourly' || rental_booking.renting_type == 'daily_hourly'">
                <!-- Same Slot For All -->
                <FormField class="w-full">
                    <FormLabel class="required">
                        {{ $t('admin::app.catalog.products.edit.types.booking.rental.same-slot-for-all-days.title') }}
    </FormLabel>
                    <FormControl type="select" name="booking[same_slot_all_days]" rules="required" v-model="rental_booking.same_slot_all_days" :label="$t('admin::app.catalog.products.edit.types.booking.rental.same-slot-for-all-days.title')">
                        <option value="1">
                            {{ $t('admin::app.catalog.products.edit.types.booking.rental.same-slot-for-all-days.yes') }}
    </option>

                        <option value="0">
                            {{ $t('admin::app.catalog.products.edit.types.booking.rental.same-slot-for-all-days.no') }}
    </option>
                    </FormControl>
                    <FormError control-name="booking[same_slot_all_days]" />
    </FormField>
    </div>

            <!-- Slots Vue Component -->
            <v-slots
                v-if="rental_booking.renting_type == 'hourly' || rental_booking.renting_type == 'daily_hourly'"
                :booking-product="rental_booking"
                :booking-type="'rental_slot'"
                :same-slot-all-days="rental_booking.same_slot_all_days"
                :min-slot-minutes="60"
            >
            </v-slots>
</template>
