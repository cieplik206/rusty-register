<!-- `v-booking-product-options`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VBookingProductOptions',
    props: ['errors', 'productOptions'],

    data() {
        return {
            isLoading: true,
            config: null,
            slots: [],
            selectedDate: '',
            selectedSlot: '',
            rentingType: 'daily',
            dateFrom: '',
            hourlyFrom: '',
        };
    },

    mounted() {
        this.loadConfig();
    },

    computed: {
        rentingTypeIsSelectable() {
            return this.config?.rental_slot?.renting_type === 'daily_hourly';
        },

        minDate() {
            const today = new Date();

            const availableFrom = this.config?.calendar?.available_from
                ? new Date(this.config.calendar.available_from + 'T00:00:00')
                : null;

            const effective = availableFrom && availableFrom > today ? availableFrom : today;

            return this.formatDate(effective);
        },

        maxDate() {
            if (this.config?.calendar?.available_every_week) {
                return '';
            }

            return this.config?.calendar?.available_to ?? '';
        },

        disabledDates() {
            const disabled = this.config?.calendar?.disabled_dates ?? [];

            const predicates = [];

            /**
             * For a rental product `valid_weekdays` reflects the days
             * that have *hourly* slot configuration. Daily rentals
             * don't depend on that schedule, so only apply the
             * weekday filter when the admin is configuring an hourly
             * slot. Non-rental types always use `valid_weekdays`.
             */
            const isRental = this.config?.type === 'rental';
            const applyWeekdays = ! isRental || this.rentingType === 'hourly';

            if (applyWeekdays) {
                const validWeekdays = this.config?.calendar?.valid_weekdays ?? [0, 1, 2, 3, 4, 5, 6];

                if (validWeekdays.length < 7) {
                    predicates.push((date) => ! validWeekdays.includes(date.getDay()));
                }
            }

            if (disabled.length) {
                predicates.push(...disabled);
            }

            return predicates;
        },

        hourlySlotOptions() {
            return this.slots.flatMap((entry) => entry.slots ?? []);
        },

        hourlyTo() {
            if (! this.hourlyFrom) {
                return '';
            }

            const match = this.hourlySlotOptions.find((s) => String(s.from_timestamp) === String(this.hourlyFrom));

            return match?.to_timestamp ?? '';
        },
    },

    methods: {
        formatDate(d) {
            const year = d.getFullYear();
            const month = String(d.getMonth() + 1).padStart(2, '0');
            const day = String(d.getDate()).padStart(2, '0');

            return `${year}-${month}-${day}`;
        },

        loadConfig() {
            this.isLoading = true;

            this.$axios
                .get(`${$route('admin.sales.booking_product.config', ':id')}`.replace(':id', this.productOptions.product.id))
                .then((response) => {
                    this.config = response.data.data;

                    if (this.config?.type === 'rental') {
                        const type = this.config.rental_slot?.renting_type;

                        this.rentingType = type === 'hourly' ? 'hourly' : 'daily';
                    }

                    this.isLoading = false;
                })
                .catch(() => {
                    this.isLoading = false;
                });
        },

        onDateChange(event) {
            const date = event?.target?.value ?? '';

            this.selectedDate = date;

            this.fetchSlots(date);
        },

        onDateFromChange(event) {
            this.dateFrom = event?.target?.value ?? '';
        },

        fetchSlots(date) {
            if (! date) {
                this.slots = [];

                return;
            }

            this.$axios
                .get(`${$route('admin.sales.booking_product.slots', ':id')}`.replace(':id', this.productOptions.product.id), {
                    params: { date },
                })
                .then((response) => {
                    this.slots = response.data.data ?? [];
                    this.selectedSlot = '';
                    this.hourlyFrom = '';
                })
                .catch(() => {
                    this.slots = [];
                });
        },
    },
})
</script>

<template>
            <div class="p-4">
                <!-- Loading -->
                <template v-if="isLoading">
                    <p class="text-sm text-gray-500 dark:text-gray-300">
                        {{ $t('admin::app.sales.orders.create.types.booking.loading') }}
    </p>
                </template>

                <!-- Loaded -->
                <template v-else-if="config">
                    <!-- Default / Appointment / Table -->
                    <template v-if="['default', 'appointment', 'table'].includes(config.type)">
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.sales.orders.create.types.booking.date') }}
    </FormLabel>
                            <FormControl type="date" name="booking[date]" rules="required" :label="$t('admin::app.sales.orders.create.types.booking.date')" :min-date="minDate" :max-date="maxDate" :disable="disabledDates" @change="onDateChange" />
                            <FormError control-name="booking[date]" />
    </FormField>
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.sales.orders.create.types.booking.slot') }}
    </FormLabel>
                            <FormControl type="select" name="booking[slot]" rules="required" v-model="selectedSlot" :label="$t('admin::app.sales.orders.create.types.booking.slot')">
                                <option value="">
                                    {{ $t('admin::app.sales.orders.create.types.booking.select-slot') }}
    </option>

                                <option v-if="! slots.length" disabled>
                                    {{ $t('admin::app.sales.orders.create.types.booking.no-slots-available') }}
    </option>

                                <option
                                    v-for="slot in slots"
                                    :value="slot.timestamp"
                                    v-text="slot.from + ' - ' + slot.to"
                                ></option>
                            </FormControl>
                            <FormError control-name="booking[slot]" />
    </FormField>
                        <!-- Optional note (table only) -->
                        <FormField v-if="config.type === 'table'">
                            <FormLabel>
                                {{ $t('admin::app.sales.orders.create.types.booking.note') }}
    </FormLabel>
                            <FormControl type="textarea" name="booking[note]" :label="$t('admin::app.sales.orders.create.types.booking.note')" />
    </FormField>
    </template>

                    <!-- Rental -->
                    <template v-else-if="config.type === 'rental'">
                        <FormField v-if="rentingTypeIsSelectable">
                            <FormLabel class="required">
                                {{ $t('admin::app.sales.orders.create.types.booking.renting-type') }}
    </FormLabel>
                            <FormControl type="select" name="booking[renting_type]" rules="required" v-model="rentingType" :label="$t('admin::app.sales.orders.create.types.booking.renting-type')">
                                <option value="daily">{{ $t('admin::app.sales.orders.create.types.booking.daily') }}</option>
                                <option value="hourly">{{ $t('admin::app.sales.orders.create.types.booking.hourly') }}</option>
                            </FormControl>
    </FormField>
                        <!-- Hidden fallback when type is fixed -->
                        <input
                            v-if="! rentingTypeIsSelectable"
                            type="hidden"
                            name="booking[renting_type]"
                            :value="rentingType"
                        >

                        <!-- Daily -->
                        <template v-if="rentingType === 'daily'">
                            <div class="grid grid-cols-2 gap-4">
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.sales.orders.create.types.booking.date-from') }}
    </FormLabel>
                                    <FormControl type="date" name="booking[date_from]" rules="required" :label="$t('admin::app.sales.orders.create.types.booking.date-from')" :min-date="minDate" :max-date="maxDate" :disable="disabledDates" @change="onDateFromChange" />
                                    <FormError control-name="booking[date_from]" />
    </FormField>
                                <FormField v-if="dateFrom">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.sales.orders.create.types.booking.date-to') }}
    </FormLabel>
                                    <FormControl type="date" name="booking[date_to]" rules="required" :label="$t('admin::app.sales.orders.create.types.booking.date-to')" :min-date="dateFrom" :max-date="maxDate" :disable="disabledDates" />
                                    <FormError control-name="booking[date_to]" />
    </FormField>
    </div>
                        </template>

                        <!-- Hourly -->
                        <template v-if="rentingType === 'hourly'">
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.sales.orders.create.types.booking.date') }}
    </FormLabel>
                                <FormControl type="date" name="booking[date]" rules="required" :label="$t('admin::app.sales.orders.create.types.booking.date')" :min-date="minDate" :max-date="maxDate" :disable="disabledDates" @change="onDateChange" />
                                <FormError control-name="booking[date]" />
    </FormField>
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.sales.orders.create.types.booking.slot') }}
    </FormLabel>
                                <FormControl type="select" name="booking[slot][from]" rules="required" v-model="hourlyFrom" :label="$t('admin::app.sales.orders.create.types.booking.slot')">
                                    <option value="">{{ $t('admin::app.sales.orders.create.types.booking.select-slot') }}</option>

                                    <option
                                        v-for="slot in hourlySlotOptions"
                                        :value="slot.from_timestamp"
                                        v-text="slot.from + ' - ' + slot.to"
                                    ></option>
                                </FormControl>
                                <input
                                    type="hidden"
                                    name="booking[slot][to]"
                                    :value="hourlyTo"
                                >

                                <FormError control-name="booking[slot][from]" />
    </FormField>
    </template>
                    </template>

                    <!-- Event -->
                    <template v-else-if="config.type === 'event'">
                        <div class="grid gap-4">
                            <div
                                v-for="ticket in config.event_tickets"
                                :key="ticket.id"
                                class="flex items-center justify-between border-b border-gray-200 pb-3 dark:border-gray-700"
                            >
                                <div class="grid gap-1">
                                    <p class="font-medium dark:text-white" v-text="ticket.name"></p>
                                    <p class="text-sm text-gray-500 dark:text-gray-300" v-text="ticket.formatted_price_text"></p>
                                </div>

                                <FormField class="mb-0!">
                                    <FormControl type="text" :name="'booking[qty][' + ticket.id + ']'" rules="numeric|min_value:0" :value="0" :max="ticket.qty || 999" :label="$t('admin::app.sales.orders.create.types.booking.quantity')" />
    </FormField>
    </div>
                        </div>
                    </template>
                </template>

                <template v-else>
                    <p class="text-sm text-red-600">
                        {{ $t('admin::app.sales.orders.create.types.booking.config-missing') }}
    </p>
                </template>
            </div>
</template>
