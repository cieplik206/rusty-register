<!-- `v-country`, ported from resources/views/admin/configuration/field-type.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VCountry',
    props: ['selectedCountry'],

    data() {
        return {
            country: this.selectedCountry,
        };
    },

    mounted() {
        this.$emitter.emit('country-changed', this.country);
    },

    methods: {
        changeCountry(selectedCountryCode) {
            this.$emitter.emit('country-changed', selectedCountryCode);
        },
    },
})
</script>

<template>
    <div>
        <slot :changeCountry="changeCountry"></slot>
    </div>
</template>
