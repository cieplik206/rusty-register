<!-- `v-time-picker`, ported from resources/views/admin/components/flat-picker/time.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VTimePicker',
    data () {
        return {
            timepicker: null,

            announcedValue: null,
        };
    },

    mounted () {
        let options = this.setOptions();

        this.activate(options);
    },

    methods: {
        setOptions () {
            let self = this;

            return {
                dateFormat: 'H:i',
                altFormat: 'H:i',
                noCalendar: true,
                altInput: true,
                enableTime: true,
                time_24hr: true,

                /**
                 * flatpickr announces a time typed into its spinners with a `change` event
                 * debounced by 300 ms, so a form submitted sooner validated the field's
                 * previous value. Announce the new value as soon as the input holds it.
                 */
                onValueUpdate: function(selectedDates, timeStr, instance) {
                    if (instance.input.value === self.announcedValue) {
                        return;
                    }

                    self.announcedValue = instance.input.value;

                    instance.input.dispatchEvent(new Event('change', { bubbles: true }));
                    instance.input.dispatchEvent(new Event('input', { bubbles: true }));
                },

                onChange: function(selectedDates, timeStr, instance) {
                    self.$emit("onChange", timeStr);
                }
            };
        },

        activate (options) {
            let element = this.$el.getElementsByTagName("input")[0];

            this.timepicker = new Flatpickr(element, options);

            this.announcedValue = element.value;
        },
    }
})
</script>

<template>
    <span class="w-full relative inline-block">
        <slot></slot>

        <i class="icon-calendar text-[24px] text-gray-400 absolute ltr:right-2 rtl:left-2 top-1/2 -translate-y-1/2"></i>
    </span>
</template>
