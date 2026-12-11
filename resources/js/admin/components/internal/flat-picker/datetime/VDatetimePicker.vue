<!-- `v-datetime-picker`, ported from resources/views/admin/components/flat-picker/datetime.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VDatetimePicker',
    props: {
        name: String,

        value: String,

        allowInput: {
            type: Boolean,
            default: true,
        },

        disable: Array,

        minDate: String,

        maxDate: String,
    },

    data: function() {
        return {
            datepicker: null
        };
    },

    mounted: function() {
        let options = this.setOptions();

        this.activate(options);
    },

    methods: {
        setOptions: function() {
            let self = this;

            return {
                allowInput: this.allowInput ?? true,
                disable: this.disable ?? [],
                minDate: this.minDate ?? '',
                maxDate: this.maxDate ?? '',
                altFormat: "Y-m-d H:i:S",
                dateFormat: "Y-m-d H:i:S",
                enableTime: true,
                time_24hr: true,
                weekNumbers: true,

                onChange: function(selectedDates, dateStr, instance) {
                    self.$emit("onChange", dateStr);
                }
            };
        },

        activate: function(options) {
            let element = this.$el.getElementsByTagName("input")[0];

            this.datepicker = new Flatpickr(element, options);
        },

        clear: function() {
            this.datepicker.clear();
        }
    }
})
</script>

<template>
    <span class="relative inline-block w-full">
        <slot></slot>

        <i class="icon-calendar pointer-events-none absolute top-1/2 -translate-y-1/2 text-2xl text-gray-400 ltr:right-2 rtl:left-2"></i>
    </span>
</template>
