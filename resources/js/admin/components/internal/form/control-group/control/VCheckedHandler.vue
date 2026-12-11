<!-- `v-checked-handler`, ported from resources/views/admin/components/form/control-group/control.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VCheckedHandler',
    props: ['field', 'checked'],

    mounted() {
        if (this.checked == '') {
            return;
        }

        this.field.checked = true;

        this.field.onChange();
    },
    render: () => null,
})
</script>
