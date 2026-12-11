<!-- `v-calendar`, ported from resources/views/admin/sales/bookings/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCalendar',
    data() {
        return {
            events: [],

            event: {},
        }
    },

    methods: {
        getBookings({ startDate, endDate }) {
            const formattedStartDate = new Date(startDate).toLocaleDateString("en-US");
            const formattedEndDate = new Date(endDate).toLocaleDateString("en-US");

            this.$axios.get(`${$route('admin.sales.bookings.get')}`, {
                params: {
                    view_type: 'calendar',
                    startDate: formattedStartDate,
                    endDate: formattedEndDate
                }
            })
            .then(response => {
                this.events = response.data.bookings;

                this.events.forEach(element => {
                    const differenceInMinutes = Math.floor((new Date(element.end) - new Date(element.start)) / (1000 * 60));
                    const totalMinutes = Math.floor(differenceInMinutes / 60) * 60 + (differenceInMinutes % 60);

                    element.time_difference = totalMinutes > 60;
                });
            })
            .catch(error => {});
        },

        toggleEvent(event) {
            this.event = event;

            this.$refs.myModal.toggle();
        },

        redirect(event) {
            window.location.href = `${$route('admin.sales.orders.view', 'order_id')}/`.replace('order_id', this.event.order_id)
        },
    },
})
</script>

<template>
            <div class="mt-6">
                <div class="calendar-container rounded-xl border border-gray-200 bg-white p-4 shadow-xs dark:border-gray-700 dark:bg-gray-900">
                    <vue-cal
                        hide-view-selector
                        :watchRealTime="true"
                        :twelveHour="true"
                        :class="'w-full h-full bagisto-calendar'"
                        :disable-views="['years', 'year', 'month', 'day']"
                        :events="events"
                        @ready="getBookings"
                        @view-change="getBookings"
                        @event-click="toggleEvent"
                    >
                        <!-- Left Arrow -->
                        <template #arrow-prev="">
                            <span class="icon-sort-left flex h-8 w-8 items-center justify-center rounded-full text-xl text-gray-500 transition-colors duration-200 hover:bg-gray-100 hover:text-gray-800 dark:text-gray-400 dark:hover:bg-gray-800 dark:hover:text-gray-100"></span>
                        </template>

                        <!-- Right Arrow -->
                        <template #arrow-next="">
                            <span class="icon-sort-right flex h-8 w-8 items-center justify-center rounded-full text-xl text-gray-500 transition-colors duration-200 hover:bg-gray-100 hover:text-gray-800 dark:text-gray-400 dark:hover:bg-gray-800 dark:hover:text-gray-100"></span>
                        </template>

                        <!-- No Events Content -->
                        <template #no-event>
                            <p class="hidden"></p>
                        </template>

                        <!-- Content -->
                        <template #event="{ event, view }">
                            <div
                                class="slot group relative h-full cursor-pointer overflow-hidden rounded-md border-l-3 text-left text-xs shadow-xs backdrop-blur-xs transition-all duration-200 hover:-translate-y-px hover:shadow-md"
                                :class="[
                                    event.status === 'pending' ? 'border-amber-500 bg-amber-50/90 hover:bg-amber-100 dark:border-amber-400 dark:bg-amber-500/15 dark:hover:bg-amber-500/25' :
                                    event.status === 'completed' ? 'border-emerald-500 bg-emerald-50/90 hover:bg-emerald-100 dark:border-emerald-400 dark:bg-emerald-500/15 dark:hover:bg-emerald-500/25' :
                                    event.status === 'closed' ? 'border-blue-500 bg-blue-50/90 hover:bg-blue-100 dark:border-blue-400 dark:bg-blue-500/15 dark:hover:bg-blue-500/25' :
                                    event.status === 'canceled' ? 'border-rose-500 bg-rose-50/90 hover:bg-rose-100 dark:border-rose-400 dark:bg-rose-500/15 dark:hover:bg-rose-500/25' :
                                    'border-emerald-500 bg-emerald-50/90 hover:bg-emerald-100 dark:border-emerald-400 dark:bg-emerald-500/15 dark:hover:bg-emerald-500/25',
                                    event.time_difference ? 'p-2' : 'px-2 py-1'
                                ]"
                            >
                                <div class="flex items-center gap-1 font-semibold text-gray-700 dark:text-gray-100">
                                    <span
                                        class="inline-block h-1.5 w-1.5 rounded-full"
                                        :class="[
                                            event.status === 'pending' ? 'bg-amber-500' :
                                            event.status === 'completed' ? 'bg-emerald-500' :
                                            event.status === 'closed' ? 'bg-blue-500' :
                                            event.status === 'canceled' ? 'bg-rose-500' :
                                            'bg-emerald-500',
                                        ]"
                                    ></span>

                                    <span class="truncate">
                                        {{ new Date(event.start).toLocaleTimeString('en-US', { hour12: true, hour: 'numeric', minute: '2-digit' }) }} - {{ new Date(event.end).toLocaleTimeString('en-US', { hour12: true, hour: 'numeric', minute: '2-digit' }) }}
                                    </span>
                                </div>

                                <div
                                    v-if="event.time_difference"
                                    class="mt-1 truncate text-[11px] font-medium text-gray-600 dark:text-gray-300"
                                    v-text="event.full_name"
                                >
                                </div>

                                <div
                                    v-if="event.time_difference && event.product_name"
                                    class="truncate text-[10px] text-gray-500 dark:text-gray-400"
                                    v-text="event.product_name"
                                >
                                </div>
                            </div>
                        </template>
                    </vue-cal>
                </div>

                <Dialog ref="myModal"><template #header>
                        <div class="flex w-full items-center justify-between gap-3">
                            <div class="flex items-center gap-3">
                                <span class="flex h-10 w-10 items-center justify-center rounded-full bg-blue-50 text-blue-600 dark:bg-blue-500/20 dark:text-blue-400">
                                    <span class="icon-calendar text-2xl"></span>
                                </span>

                                <div>
                                    <div class="text-lg font-semibold text-gray-900 dark:text-white">
                                        {{ $t('admin::app.sales.booking.calendar.booking-details') }}
    </div>

                                    <div class="text-xs text-gray-500 dark:text-gray-400">
                                        #{{ event.order_id }}
                                    </div>
                                </div>
                            </div>

                            <span
                                class="ml-auto mr-2 inline-flex w-fit shrink-0 items-center gap-1.5 rounded-full px-3 py-1 text-xs font-semibold"
                                :class="[
                                    event.status === 'pending' ? 'bg-amber-100 text-amber-700 dark:bg-amber-500/20 dark:text-amber-300' :
                                    event.status === 'completed' ? 'bg-emerald-100 text-emerald-700 dark:bg-emerald-500/20 dark:text-emerald-300' :
                                    event.status === 'closed' ? 'bg-blue-100 text-blue-700 dark:bg-blue-500/20 dark:text-blue-300' :
                                    event.status === 'canceled' ? 'bg-rose-100 text-rose-700 dark:bg-rose-500/20 dark:text-rose-300' :
                                    'bg-emerald-100 text-emerald-700 dark:bg-emerald-500/20 dark:text-emerald-300',
                                ]"
                            >
                                <span
                                    class="inline-block h-1.5 w-1.5 rounded-full"
                                    :class="[
                                        event.status === 'pending' ? 'bg-amber-500' :
                                        event.status === 'completed' ? 'bg-emerald-500' :
                                        event.status === 'closed' ? 'bg-blue-500' :
                                        event.status === 'canceled' ? 'bg-rose-500' :
                                        'bg-emerald-500',
                                    ]"
                                ></span>

                                <span v-text="
                                    event.status === 'completed' ? `${$t('admin::app.sales.booking.calendar.done')}` :
                                    event.status === 'pending' ? `${$t('admin::app.sales.booking.calendar.pending')}` :
                                    event.status === 'canceled' ? `${$t('admin::app.sales.booking.calendar.canceled')}` :
                                    event.status === 'closed' ? `${$t('admin::app.sales.booking.calendar.closed')}` :
                                    event.status"
                                >
                                </span>
                            </span>
                        </div>
                    </template><template #content>
                        <div class="grid gap-5 text-sm font-normal">
                            <!-- Booking info -->
                            <div class="grid grid-cols-[120px_auto] gap-x-3 gap-y-2.5 rounded-lg border border-gray-100 bg-gray-50/60 p-4 dark:border-gray-700 dark:bg-gray-800/60">
                                <!-- Booking Date -->
                                <div
                                    class="text-gray-500 dark:text-gray-400"
                                    v-text="`${$t('admin::app.sales.booking.calendar.booking-date')}`"
                                >
                                </div>

                                <div
                                    class="font-medium text-gray-900 dark:text-gray-100"
                                    v-text="new Date(event.created_at).toLocaleDateString('en-GB', { day: '2-digit', month: 'short', year: 'numeric' })"
                                >
                                </div>

                                <!-- Product -->
                                <div
                                    class="text-gray-500 dark:text-gray-400"
                                    v-text="`${$t('admin::app.sales.booking.calendar.product')}`"
                                >
                                </div>

                                <div
                                    class="font-medium text-gray-900 dark:text-gray-100"
                                    v-text="event.product_name"
                                >
                                </div>

                                <!-- Booking Attributes (same order as cart) -->
                                <template
                                    v-if="event.attributes?.length"
                                    v-for="attribute in event.attributes"
                                >
                                    <div
                                        class="text-gray-500 dark:text-gray-400"
                                        v-text="attribute.attribute_name"
                                    >
                                    </div>

                                    <div
                                        class="font-medium text-gray-900 dark:text-gray-100"
                                        v-text="attribute.option_label"
                                    >
                                    </div>
                                </template>

                                <!-- Order Id -->
                                <div
                                    class="text-gray-500 dark:text-gray-400"
                                    v-text="`${$t('admin::app.sales.booking.calendar.order-id')}`"
                                >
                                </div>

                                <div class="font-medium text-gray-900 dark:text-gray-100">
                                    #{{ event.order_id }}
                                </div>
                            </div>

                            <!-- Customer info -->
                            <div class="grid gap-3 rounded-lg border border-gray-100 bg-gray-50/60 p-4 text-gray-700 dark:border-gray-700 dark:bg-gray-800/60 dark:text-gray-200">
                                <p class="text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400">
                                    Customer
                                </p>

                                <!-- Customer Name -->
                                <div class="flex items-center gap-2.5">
                                    <span class="icon-customer text-xl text-gray-400 dark:text-gray-500"></span>

                                    <span class="font-medium" v-text="event.full_name"></span>
                                </div>

                                <!-- Customer Email -->
                                <div class="flex items-center gap-2.5">
                                    <span class="icon-mail text-xl text-gray-400 dark:text-gray-500"></span>

                                    <span v-text="event.email"></span>
                                </div>

                                <!-- Customer Phone Number -->
                                <div class="flex items-center gap-2.5">
                                    <span class="icon-phone text-xl text-gray-400 dark:text-gray-500"></span>

                                    <span v-text="event.contact"></span>
                                </div>

                                <!-- Customer Address -->
                                <div class="flex items-start gap-2.5">
                                    <span class="icon-location mt-0.5 text-xl text-gray-400 dark:text-gray-500"></span>

                                    <span class="leading-relaxed">
                                        <template v-if="event.address">
                                            {{ event.address.split('\n').join(', ') }}
                                        </template>

                                        {{ event.city }},
                                        {{ event.state }},
                                        {{ event.country }}
                                        {{ event.postcode }}
                                    </span>
                                </div>
                            </div>
                        </div>
                    </template><template #footer>
                        <button
                            class="primary-button h-9 p-2.5 text-base"
                            @click="redirect"
                        >
                            {{ $t('admin::app.sales.booking.calendar.view-details') }}
    </button>
                    </template>
                    <!-- Modal Header -->

                    <!-- Modal Content -->

                    <!-- Modal Footer -->

                </Dialog>
    </div>
</template>
